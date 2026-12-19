//! Use the same executable as both parent and launcher, as the shipped CLI does.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
#[tokio::main]
async fn main() {
    use hashgentic::sandbox::{command, windows::broker_if_requested, Net};
    use hashgentic::shell::run_prepared;
    use std::{fs, time::Duration};

    broker_if_requested();
    let mappings = || {
        let tool = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\subst.exe");
        let output = std::process::Command::new(tool).output().unwrap();
        assert!(output.status.success());
        output.stdout
    };
    let original = mappings();
    let temp = tempfile::tempdir().unwrap();
    let parent = temp.path().canonicalize().unwrap();
    let project = parent.join("Project folder");
    let extra = parent.join("Second");
    let cwd = project.join("sub");
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir_all(project.join(".git/hooks")).unwrap();
    fs::create_dir(&extra).unwrap();
    fs::write(project.join(".git/config"), "original").unwrap();
    fs::write(project.join(".env"), "private").unwrap();
    fs::write(extra.join("input.txt"), "input marker").unwrap();
    fs::write(cwd.join("old.txt"), "old").unwrap();
    let roots = [project.clone(), extra.clone()];
    assert!(command("echo test", &roots, &parent, Net::Off).is_none());
    assert!(command("echo test", &[], &cwd, Net::On).is_none());
    let run = |line: &str, net| run_prepared(command(line, &roots, &cwd, net).unwrap(), Duration::from_secs(30));
    let (out, code) = run(
        r#"type ..\..\Second\input.txt && echo result>"new file.txt" && echo updated>old.txt && echo diagnostic 1>&2 && exit /b 7"#,
        Net::Off,
    ).await;
    assert_eq!(code, 7, "{out}");
    assert!(out.contains("input marker") && out.contains("diagnostic"), "{out}");
    assert_eq!(fs::read_to_string(cwd.join("new file.txt")).unwrap().trim(), "result");
    assert_eq!(fs::read_to_string(cwd.join("old.txt")).unwrap().trim(), "updated");

    let (deletion, status) = run("del old.txt && echo done", Net::On).await;
    let deleted = !cwd.join("old.txt").exists();
    if !deleted || status != 0 {
        eprintln!("Delete exited with {status}: {deletion}");
        for line in [
            "dir /b",
            "type old.txt",
            "echo test>local.txt && del local.txt",
            "del old.txt",
        ] {
            let (out, code) = run(line, Net::Off).await;
            eprintln!("{line} returned {code}: {out}");
        }
    }
    let (out, code) = run("if defined HASHGENTIC_TEST_PARENT exit /b 3", Net::Off).await;
    assert_eq!(code, 0, "{out}");
    let outside = temp.path().join("outside.txt");
    let (out, code) = run(
        &format!(r#"cmd.exe /d /c echo denied>"{}""#, outside.display()),
        Net::Off,
    )
    .await;
    assert_ne!(code, 0, "{out}");
    assert!(!outside.exists());
    let (out, code) = run(r#"type ..\.env"#, Net::Off).await;
    assert_ne!(code, 0, "{out}");
    assert!(!out.contains("private"));
    for line in [r#"echo no>..\.git\config"#, r#"echo no>..\.git\hooks\pre-commit"#] {
        let (out, code) = run(line, Net::Off).await;
        assert_ne!(code, 0, "{out}");
    }
    assert_eq!(fs::read_to_string(project.join(".git/config")).unwrap(), "original");
    assert!(!project.join(".git/hooks/pre-commit").exists());
    let fetch = "curl.exe -sS --max-time 10 https://example.com";
    let (out, code) = run(fetch, Net::Off).await;
    assert!(matches!(code, 6 | 7 | 28), "{out}");
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        let (out, code) = run(fetch, Net::On).await;
        assert_eq!(code, 0, "{out}");
        assert!(!out.is_empty());
    }
    let wait = command(
        "echo pending>early.txt & for /L %i in (1,1,2147483647) do @rem wait",
        &roots,
        &cwd,
        Net::Off,
    )
    .unwrap();
    let (out, code) = run_prepared(wait, Duration::from_secs(2)).await;
    assert!(code == -1 && out.contains("ended after"), "{out}");
    assert!(!cwd.join("early.txt").exists());
    assert!(mappings() == original, "a temporary drive mapping remained");
    assert_eq!(status, 0, "{deletion}");
    assert!(deleted && deletion.contains("done"));
    let (out, code) = run("dir /b", Net::Off).await;
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("new file.txt"));
    println!("Windows AppContainer command checks passed");
}
