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
<img alt="Version 1.2.1" src="https://img.shields.io/badge/v1.2.1-2d333b?style=flat-square">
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
<tr><td width="28%" valign="top"><b>Proven, not promised</b></td><td valign="top">After a test-relevant change, it names the command that passed. If tests fail, it says "Not proven". For documents or media, it can check the deliverable itself.</td></tr>
<tr><td width="28%" valign="top"><b>Any model</b></td><td valign="top">Free local models through Ollama or LM Studio, or ten cloud providers with your key. A backup takes over when one is down.</td></tr>
<tr><td width="28%" valign="top"><b>You stay in charge</b></td><td valign="top">It asks before every change. Four levels on <code>shift+tab</code>; deleting files and installing software ask every time, even in auto. A blocklist it cannot cross, a sandbox on macOS and Linux, and <code>/undo</code>.</td></tr>
<tr><td width="28%" valign="top"><b>Smooth to use</b></td><td valign="top">Answers in full colour, live thinking, a gliding scroll, text prediction, five themes. Nothing flickers.</td></tr>
<tr><td width="28%" valign="top"><b>Makes motion graphics</b></td><td valign="top">Build animated scenes, review selected frames, export films with live progress and narrate them offline.</td></tr>
<tr><td width="28%" valign="top"><b>Does more than code</b></td><td valign="top">Word, Excel, PowerPoint and PDF, the web, pictures, and video as frames when ffmpeg is installed. It also looks after your computer (what is taking space, app errors, the network) and uses your TV: Roku, Chromecast, LG, Samsung, Apple TV and Android TV.</td></tr>
</table>

## Motion graphics in your terminal

[<img src="docs/assets/release/1.2.0/banner.svg" alt="HashGentic 1.2 Motion. Type it. Hear it. Roll it." width="100%">](https://github.com/Hash-7777/HashGentic-CLI/releases/tag/v1.2.0)

Build an animated product teaser, a release reel, or a moving explainer directly in a project. HashGentic prepares a timed canvas page with a drawing kit for text reveals, keyframed camera moves, easing, and layered scenes. Pass a brief and take number during setup for a suggested palette, type pair, camera moves and tempo. Still reviews flag sampled issues using the image and any declared text boxes and effects. Pick frames to review, preview a short stretch, then approve a versioned export.

> Make a 15-second motion graphics teaser using the assets in this project. Show stills at the opening, the first transition, and the title reveal. Preview the first five seconds, then ask before exporting the 4K landscape cut and a separate vertical reel.

Motion includes **14 export presets** covering 4K and 1080p landscape, vertical reels, square and portrait layouts, a phone preview, H.264, HEVC, ProRes with optional alpha, WebM, GIF, and PNG frames. A supported browser renders the locally served film page in a temporary profile. An installed `ffmpeg` encodes the video. You can include a local WAV and follow the frame count as the export runs. Press `Ctrl+K` to stop an active export. The active run keeps its original permission label in view. A checklist shows the current item and how many have finished.

### Add an offline narrator

HashGentic synthesizes and masters speech in its Rust engine. Choose US English (`en-us`), British English (`en-gb`), Spanish from Spain (`es-es`), or Italian (`it-it`). Download the matching ZIP and extract its locale folders to `~/.hashgentic/voices/`, or set `HASHGENTIC_VOICE_ROOT` to the folder containing them. Each pack includes its model card and attribution. [US English pack](https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.2.0/hashgentic-english-voice-pack.zip) · [British English, Spanish and Italian packs](https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.2.0/hashgentic-additional-voice-packs.zip)

> Use the offline film_voice tool to narrate this script in British English (en-gb) at pace 0.95. Save a mastered WAV as narration.wav. Script: [your text].

The interactive narrator asks for language and accent before synthesis. Choose a listed voice or enter its code. For direct terminal use, pass an explicit `--voice` with the script file.

```sh
hashgentic --voice en-gb --voice-pace 0.95 --voice-sample script.txt --voice-output narration.wav
```

Set `--voice-pace` from `0.80` to `1.20`. The result is centered 48 kHz, 24-bit stereo WAV. The narrator leaves longer pauses for questions, ellipses and paragraph breaks. A de-esser softens strong high-frequency sounds before level matching. The mastering pass targets −14 LUFS with a −1 dBTP true-peak ceiling, and the CLI reports the measured levels. Use `--voice-pack /path/to/locale-folder` to choose a pack for one CLI run. Match the script language to the voice and audition unusual names before a final take.

#### Direct the delivery

Leave the script unmarked for the original voice. For a change of emotion, start a line with a cue followed by spoken words. It applies until the next cue. The agent and direct CLI share the same script format.

```text
[curious] Did you see that?
[surprised] Oh! There it is.
[relieved] We made it.
[neutral] Here is what changed.
```

Other cues include `[warm]`, `[calm]`, `[excited]`, `[hesitant]`, `[sad]` and `[urgent]`. These adjust pace, pauses, pitch and level. Pitch bends also affect timbre and duration. Write reactions as spoken words in the chosen language. The narrator cannot produce recorded laughter or gasps. Reserve square brackets for cues and audition the result before timing the edit.

[What changed in v1.2.1](docs/release-notes/v1.2.1.md) · [Motion 1.2 release notes](docs/release-notes/v1.2.0.md)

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

**2. Open it.** HashGentic starts on your Desktop when it exists. Choose a project with `-C`.

```bash
hashgentic -C /path/to/your-project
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

New releases use one app archive per OS. The Linux and macOS archives contain both
Intel and ARM builds. The Windows ZIP contains the x86-64 build. The voice packs are
separate downloads linked above. The installers check the SHA-256 digest published by
GitHub for each new archive, and use the companion checksum for older releases.

**The builds are unsigned.** After a manual download on macOS, run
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
