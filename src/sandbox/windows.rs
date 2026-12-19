//! The parent owns the temporary files and profile even when the launcher is killed.
//! Only the launcher enters the kill-on-close job. No project ACLs are changed.
mod workspace;

use super::Net;
use crate::shell::{run_process, StopSignal};
use rappct::{
    acl, AppContainerProfile, JobLimits, KnownCapability, LaunchOptions, SecurityCapabilitiesBuilder, StdioConfig,
};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::process::Command;
use win32job::{ExtendedLimitInfo, Job};
use workspace::Workspace;

const BROKER: &str = "--internal-appcontainer";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub(super) fn shell() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("SystemRoot")?).join(r"System32\cmd.exe");
    (path.is_absolute() && path.is_file()).then_some(path)
}

struct Profile(AppContainerProfile);

// Some cmd built-ins query the volume root before working on a file.
// Give them a root inside the disposable tree, without opening the host drive.
struct Drive {
    tool: PathBuf,
    letter: String,
    base: PathBuf,
}

impl Drive {
    fn map(work: &Workspace) -> Result<Self> {
        let tool = shell().ok_or("cmd.exe missing")?.with_file_name("subst.exe");
        let path = work.temp.path().canonicalize()?;
        let base = crate::tools::display_path(&path).to_owned();
        // subst refuses occupied letters. Only keep a successful mapping.
        for letter in ('D'..='Z').rev() {
            let letter = format!("{letter}:");
            let mapped = std::process::Command::new(&tool)
                .current_dir(tool.parent().unwrap())
                .arg(&letter)
                .arg(&base)
                .output()?;
            if mapped.status.success() {
                return Ok(Self { tool, letter, base });
            }
        }
        Err("a free drive letter is required for the temporary project".into())
    }

    fn path(&self, path: &Path) -> Result<PathBuf> {
        Ok(PathBuf::from(format!("{}\\", self.letter)).join(path.strip_prefix(&self.base)?))
    }
}

impl Drop for Drive {
    fn drop(&mut self) {
        fn identity(path: &Path) -> io::Result<(u64, u64)> {
            let info = winapi_util::file::information(winapi_util::Handle::from_path_any(path)?)?;
            Ok((info.volume_serial_number(), info.file_index()))
        }
        let root = PathBuf::from(format!("{}\\", self.letter));
        if let (Ok(expected), Ok(actual)) = (identity(&self.base), identity(&root)) {
            if expected == actual {
                let _ = std::process::Command::new(&self.tool)
                    .current_dir(self.tool.parent().unwrap())
                    .args([&self.letter, "/D"])
                    .output();
            }
        }
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = self.0.clone().delete();
    }
}

impl Profile {
    fn create() -> Result<Self> {
        let mut bytes = [0u8; 16];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut bytes)
            .map_err(|_| "could not generate a profile name")?;
        let name = format!("HashGentic.{:032x}", u128::from_le_bytes(bytes));
        Ok(Self(AppContainerProfile::ensure(
            &name,
            &name,
            Some("HashGentic project command"),
        )?))
    }
}

pub struct Request {
    line: String,
    roots: Vec<PathBuf>,
    cwd: PathBuf,
    net: Net,
    read_only: bool,
}

impl Request {
    pub(super) fn new(line: &str, roots: &[PathBuf], cwd: &Path, net: Net) -> Option<Self> {
        shell()?;
        if line.contains('\0') || !roots.iter().any(|r| cwd.starts_with(r)) {
            return None;
        }
        Some(Self {
            line: line.into(),
            roots: roots.to_vec(),
            cwd: cwd.into(),
            net,
            read_only: false,
        })
    }

    pub(crate) fn agent(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    fn prepare(self) -> Result<(Profile, Drive, Workspace, Command)> {
        let profile = Profile::create()?;
        let work = Workspace::new(&self.roots, &self.cwd)?;
        // Commands can resolve the parents of the mirrored folders. Give
        // delete-child rights only inside those copies and scratch space.
        acl::grant_to_package(
            acl::ResourcePath::Directory(work.temp.path().into()),
            &profile.0.sid,
            acl::AccessMask(0x0012_00a9),
        )?;
        const MODIFY: u32 = 0x0013_01bf;
        const FILE_DELETE_CHILD: u32 = 0x40;
        for path in work.writable() {
            acl::grant_to_package(
                acl::ResourcePath::Directory(path.into()),
                &profile.0.sid,
                acl::AccessMask(MODIFY | FILE_DELETE_CHILD),
            )?;
        }
        let drive = Drive::map(&work)?;
        let mut launcher = Command::new(std::env::current_exe()?);
        launcher
            .current_dir(shell().ok_or("cmd.exe missing")?.parent().unwrap())
            .arg(BROKER)
            .arg(&profile.0.name)
            .arg(if self.net == Net::On { "internet" } else { "offline" })
            .arg(drive.path(&work.cwd)?)
            .arg(drive.path(&work.scratch)?)
            .arg(self.line)
            .env_remove("RAPPCT_TEST_NO_CWD");
        Ok((profile, drive, work, launcher))
    }

    pub(crate) async fn run(
        self,
        limit: Duration,
        last: Option<Arc<Mutex<String>>>,
        stop: StopSignal,
    ) -> (String, i32) {
        let read_only = self.read_only;
        let start = std::time::Instant::now();
        let preparation = tokio::task::spawn_blocking(move || self.prepare());
        let prepared = tokio::select! {
            result = tokio::time::timeout(limit, preparation) => result,
            _ = stop.wait() => return ("stopped by the person".into(), -1),
        };
        let (_profile, drive, work, mut cmd) = match prepared {
            Ok(Ok(Ok(ready))) => ready,
            Ok(Ok(Err(e))) => return (format!("Windows sandbox preparation failed: {e}"), -1),
            _ => return ("Windows sandbox preparation interrupted.".into(), -1),
        };
        let (out, code) = run_process(&mut cmd, limit.saturating_sub(start.elapsed()), last, stop).await;
        drop(drive);
        if code == -1 || read_only {
            return (out, code);
        }
        match tokio::task::spawn_blocking(move || work.apply()).await {
            Ok(Ok(())) => (out, code),
            Ok(Err(e)) => (
                format!("{out}\nWindows sandbox could not apply project changes: {e}"),
                -1,
            ),
            Err(_) => (format!("{out}\nWindows sandbox update interrupted."), -1),
        }
    }
}

fn environment(temp: &Path, exe: &Path) -> Vec<(OsString, OsString)> {
    let mut vars = Vec::new();
    for key in [
        "NUMBER_OF_PROCESSORS",
        "OS",
        "PATH",
        "PATHEXT",
        "PROCESSOR_ARCHITECTURE",
        "ProgramData",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "SystemDrive",
        "SystemRoot",
        "WINDIR",
    ] {
        if let Some(value) = std::env::var_os(key) {
            vars.push((OsString::from(key), value));
        }
    }
    for key in ["APPDATA", "HOME", "LOCALAPPDATA", "TEMP", "TMP", "USERPROFILE"] {
        vars.push((key.into(), temp.into()));
    }
    vars.push(("ComSpec".into(), exe.into()));
    vars.push(("GIT_OPTIONAL_LOCKS".into(), "0".into()));
    vars.push(("NoDefaultCurrentDirectoryInExePath".into(), "1".into()));
    vars.sort_by_key(|(key, _)| key.to_ascii_lowercase());
    vars
}

fn launch(name: &str, net: Net, cwd: &Path, temp: &Path, line: &str) -> Result<i32> {
    let sid = rappct::derive_sid_from_name(name)?;
    let mut builder = SecurityCapabilitiesBuilder::new(&sid);
    if net == Net::On {
        builder = builder.with_known(&[KnownCapability::InternetClient]);
    }
    let capabilities = builder.build()?;
    let exe = shell().ok_or("cmd.exe missing")?;
    let opts = LaunchOptions {
        cmdline: Some(format!(r#""{}" /D /S /C "{}""#, exe.display(), line)),
        env: Some(environment(temp, &exe)),
        exe,
        cwd: Some(cwd.into()),
        stdio: StdioConfig::Pipe,
        join_job: Some(JobLimits {
            kill_on_job_close: true,
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut child = rappct::launch_in_container_with_io(&capabilities, &opts)?;
    drop(child.stdin.take());
    let mut stdout = child.stdout.take().ok_or("missing stdout")?;
    let mut stderr = child.stderr.take().ok_or("missing stderr")?;
    let out = std::thread::spawn(move || io::copy(&mut stdout, &mut io::stdout()));
    let err = std::thread::spawn(move || io::copy(&mut stderr, &mut io::stderr()));
    let code = child.wait(None)?;
    out.join().map_err(|_| "stdout interrupted")??;
    err.join().map_err(|_| "stderr interrupted")??;
    Ok(code as i32)
}

// Join before creating any child. The OS closes this handle when the launcher
// exits, including when the parent stops it during a timeout or cancellation.
fn broker(args: &[OsString]) -> Result<i32> {
    let [profile, mode, cwd, temp, line] = args else {
        return Err("invalid launcher arguments".into());
    };
    let name = profile.to_str().ok_or("invalid profile")?;
    if !name
        .strip_prefix("HashGentic.")
        .is_some_and(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err("invalid profile".into());
    }
    let job = Job::create_with_limit_info(ExtendedLimitInfo::new().limit_kill_on_job_close())?;
    job.assign_current_process()?;
    let _ = job.into_handle();
    let net = if mode == "internet" { Net::On } else { Net::Off };
    launch(
        name,
        net,
        Path::new(cwd),
        Path::new(temp),
        line.to_str().ok_or("invalid command")?,
    )
}

pub fn broker_if_requested() {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() == Some(BROKER.as_ref()) {
        std::process::exit(broker(&args.collect::<Vec<_>>()).unwrap_or_else(|e| {
            eprintln!("Windows sandbox launch failed: {e}");
            126
        }));
    }
}

pub fn probe() -> &'static str {
    if Profile::create().is_ok() && shell().is_some() {
        "Windows AppContainer (checked again at launch)"
    } else {
        "Windows AppContainer unavailable"
    }
}
