<div align="center">

<img src="docs/assets/hero.svg" alt="Four HashGentic terminal windows: the settings in the light Ivory theme, a run showing its change and asking Change this file?, a finished run proven by the project's tests, and an Excel task that made a workbook with 41 formulas and 0 errors" width="100%">

# HashGentic

### The coding agent for your terminal, written in Rust. Proven by your own tests.

Any model. Asks before it changes a file. Done only when your tests pass.<br>
One Rust binary for Linux, macOS and Windows. No runtime, no account, no telemetry.

<a href="https://github.com/Hash-7777/HashGentic-CLI"><img alt="Star on GitHub" src="https://img.shields.io/github/stars/Hash-7777/HashGentic-CLI?style=flat-square&label=Star&logo=github&color=8b6d2c&labelColor=373e47&logoColor=e8eaed"></a>
<a href="https://github.com/Hash-7777/HashGentic-CLI/releases/latest"><img alt="Download" src="https://img.shields.io/badge/Download-238636?style=flat-square&logo=github&logoColor=ffffff"></a>
<a href="https://github.com/Hash-7777/HashGentic-CLI/actions/workflows/ci.yml"><img alt="Checks" src="https://github.com/Hash-7777/HashGentic-CLI/actions/workflows/ci.yml/badge.svg"></a>
<br>
<img alt="MIT" src="https://img.shields.io/badge/MIT-2d333b?style=flat-square">
<img alt="Linux" src="https://img.shields.io/badge/Linux-2d333b?style=flat-square&logo=linux&logoColor=c9d1d9">
<img alt="macOS" src="https://img.shields.io/badge/macOS-2d333b?style=flat-square&logo=apple&logoColor=c9d1d9">
<img alt="Windows" src="https://img.shields.io/badge/Windows-2d333b?style=flat-square&logo=windows&logoColor=c9d1d9">
<img alt="Written in Rust" src="https://img.shields.io/badge/Rust-2d333b?style=flat-square&logo=rust&logoColor=c9d1d9">
<img alt="Version 1.2.0" src="https://img.shields.io/badge/v1.2.0-2d333b?style=flat-square">
<a href="https://github.com/Hash-7777/HashGentic-CLI/releases"><img alt="Total downloads" src="https://img.shields.io/github/downloads/Hash-7777/HashGentic-CLI/total?style=flat-square&label=downloads&color=2d333b&labelColor=2d333b&logo=github&logoColor=c9d1d9"></a>

</div>

<br>

```text
› the tests in test_textutil.py fail. Add the missing function.

  read      textutil.py
  read      test_textutil.py
  changed   textutil.py                  +28
  ran       python3 -m unittest          6 passed

  [ proven ] python3 -m unittest test_textutil -v passed after the change
```

<table>
<tr><td width="28%" valign="top"><b>Proven, not promised</b></td><td valign="top">Done means your own tests pass, and it names the command that proved it. If they still fail, it says "Not proven".</td></tr>
<tr><td width="28%" valign="top"><b>Any model</b></td><td valign="top">Free local models through Ollama or LM Studio, or ten cloud providers with your key. A backup takes over when one is down.</td></tr>
<tr><td width="28%" valign="top"><b>You stay in charge</b></td><td valign="top">It asks before every change. Four levels on <code>shift+tab</code>; deleting files and installing software ask every time, even in auto. A blocklist it cannot cross, a sandbox on macOS and Linux, and <code>/undo</code>.</td></tr>
<tr><td width="28%" valign="top"><b>Smooth to use</b></td><td valign="top">Answers in full colour, live thinking, a gliding scroll, text prediction, five themes. Nothing flickers.</td></tr>
<tr><td width="28%" valign="top"><b>Does more than code</b></td><td valign="top">Word, Excel, PowerPoint and PDF, the web, pictures, and video as frames when ffmpeg is installed. It also looks after your computer (what is taking space, app errors, the network) and uses your TV: Roku, Chromecast, LG, Samsung, Apple TV and Android TV.</td></tr>
</table>

## Built in Rust

Rust is why HashGentic is one file you download and run, and why it holds up when the
model, the terminal or the network does not.

| | |
|---|---|
| **Nothing to install first** | One compiled binary. No Node, no Python, no runtime, no package manager: five builds for Linux, macOS and Windows on Intel and ARM. |
| **Memory-safe by the compiler** | Not one line of `unsafe` in HashGentic's own code, and the compiler refuses any that is added (`#![forbid(unsafe_code)]`). |
| **Built to stay smooth** | An async core keeps the screen drawing while the model streams and commands run. Each frame reaches the terminal in one piece, and only the lines on screen are drawn. |
| **Guards you cannot edit away** | The blocklist for keys, `.env` files, credentials and destructive commands is compiled into the binary, not read from a file. Commands run in the system sandbox on macOS and in bubblewrap on Linux. |
| **Failures stay small** | A failure in one step becomes a notice on screen and a line in `~/.hashgentic/crash.log`, and the program keeps going. |

## Install

**1. Get it.** Paste one line into your terminal.

macOS and Linux:

```bash
curl -fsSL https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.sh | sh
```

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.ps1 | iex
```

No Rust, no admin rights. The installer downloads the build for your system, checks its
checksum, and puts `hashgentic` on your path (it says so if you need to open a new terminal).

**2. Open it in a project.**

```bash
cd your-project
hashgentic
```

**3. Pick a model.** The model list opens by itself the first time.

- **Free, on your computer:** install [Ollama](https://ollama.com), run `ollama pull qwen2.5-coder:7b`,
  and pick it in the list.
- **Cloud:** pick a provider's **add your key** row and paste your key.

Then type what to build or fix, and press enter.

<details>
<summary><b>Update, uninstall, or build from source</b></summary>

<br>

**Update:** run the same install line again.

**Uninstall:** delete the `hashgentic` file it printed at install (`rm "$(command -v hashgentic)"` on
macOS and Linux; `%LOCALAPPDATA%\HashGentic` on Windows), and `~/.hashgentic/` for your settings and history.

**Build from source** with Rust 1.85 or newer:

```bash
cargo install --git https://github.com/Hash-7777/HashGentic-CLI
```

**The builds are not signed.** The installers check each download's checksum against the
`.sha256` file beside it. After a manual download on macOS, run
`xattr -d com.apple.quarantine hashgentic` once; on Windows, choose **More info**, then
**Run anyway** if SmartScreen asks.

</details>

## See it

<img src="docs/assets/screen-run.svg" alt="A run: the request, the folded thinking, a plan of three parts, two files read, the change as added and removed lines, and the question Change this file? with y, a and n" width="100%">

<img src="docs/assets/screen-proven.svg" alt="A finished run: the file changed, npm test ran with 14 passed, the plan done, a proven mark, the answer, and a faint suggested reply in the message box" width="100%">

Every picture is drawn from the real screen by [`tests/readme_art.rs`](tests/readme_art.rs).

## Good to know

**Free?** Yes. MIT, no paid tier. You pay your model provider, or nothing with a local model.<br>
**Offline?** Yes, with a local model. The web and cloud models need the internet.<br>
**My code?** It goes only to the model you picked. There is no HashGentic server.<br>
**My keys?** Saved in `~/.hashgentic/keys.toml`, readable by you only, not encrypted. Keys in the environment are never written down.<br>
### Film export

For a movie request, HashGentic can prepare a film folder, review timed stills and export a versioned video with frame progress. The film page runs in a private browser profile and uses assets in its film directory. Video encoding uses an installed `ffmpeg`. Use a supplied WAV or generate a narration WAV with the offline voice tool.

An active run shows its original permission level in the header. Permission changes apply to the next run. The current item and completed count stay visible when the agent has posted a checklist.

### Offline narration

HashGentic synthesizes narration in-process with its Rust engine and checksum-verified voice packs. Choose US English (`en-us`), British English (`en-gb`), Spanish from Spain (`es-es`), or Italian (`it-it`). Speech generation runs offline. Use a release build for auditions.

```sh
hashgentic --voice es-es --voice-pack /path/to/es-es --voice-sample script.txt --voice-output audition.wav
```

Set `HASHGENTIC_VOICE_ROOT` to a folder containing the extracted locale folders for interactive film work. The default root is `~/.hashgentic/voices`. An existing US pack under `english` still works. The single-pack `HASHGENTIC_VOICE_PACK` setting is also supported when a root is absent. Match the script language to the voice.

Narration exports are 48 kHz, 24-bit stereo WAVs with centered speech. The mastering pass targets −14 LUFS and a true-peak ceiling of −1 dBTP. The CLI reports the measured levels. Use `--voice-pace` to adjust speaking speed between `0.80` and `1.20`. In the film tool, the same setting is called `pace`. Pronunciation of names and unusual spellings can vary. Each pack carries its model card and attribution.

**Windows?** Works on Windows 10 and 11, without the sandbox: every command is asked first there.

Everything else, from every key and command to how the sandbox works, is in the
**[guide](docs/GUIDE.md)** and **[SECURITY.md](docs/SECURITY.md)**.

## The Hash family

[**HashCortx**](https://github.com/Hash-7777/HashCortX), the AI workspace on your desktop ·
[**HashCerebrum**](https://github.com/Hash-7777/HashCerebrum), medical research with a 3D brain ·
[**HashMeterAi**](https://github.com/Hash-7777/HashMeterAi), an honest meter for your AI usage ·
[**HashNotch**](https://github.com/Hash-7777/HashNotch), the MacBook notch as a live activity island

## Star History

<a href="https://www.star-history.com/?type=date&repos=Hash-7777%2FHashGentic-CLI">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=Hash-7777/HashGentic-CLI&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=Hash-7777/HashGentic-CLI&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=Hash-7777/HashGentic-CLI&type=date&legend=top-left" />
 </picture>
</a>
<div align="center">

**If HashGentic saves you an afternoon, [star it](https://github.com/Hash-7777/HashGentic-CLI) so others find it.**

[Download](https://github.com/Hash-7777/HashGentic-CLI/releases/latest) · [Guide](docs/GUIDE.md) · [Changelog](CHANGELOG.md) · [Security](docs/SECURITY.md) · by [Seif Hashish](https://github.com/Hash-7777) · [MIT](LICENSE)

</div>
