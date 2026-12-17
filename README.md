<div align="center">

# HashGentic

**A Rust coding agent for your terminal, with motion graphics and offline voice.**

<img src="docs/assets/hero.svg" width="100%" alt="Two HashGentic terminal views showing a code change and the voice language and accent picker.">

**[Download v1.2.1](https://github.com/Hash-7777/HashGentic-CLI/releases/latest)** &nbsp; · &nbsp; [Quick start](#quick-start) &nbsp; · &nbsp; [Motion graphics](#motion-graphics) &nbsp; · &nbsp; [Offline voice](#offline-voice) &nbsp; · &nbsp; [Guide](docs/GUIDE.md)

[![Checks](https://github.com/Hash-7777/HashGentic-CLI/actions/workflows/ci.yml/badge.svg)](https://github.com/Hash-7777/HashGentic-CLI/actions/workflows/ci.yml)
[![MIT license](https://img.shields.io/badge/license-MIT-393441?style=flat-square)](LICENSE)
[![Stars](https://img.shields.io/github/stars/Hash-7777/HashGentic-CLI?style=flat-square&color=e58452)](https://github.com/Hash-7777/HashGentic-CLI/stargazers)

</div>

Ask HashGentic to fix a bug, turn a release into a motion graphic, or record a voiceover from a script. You can review the code, the frames and the narration in the same project.

Bring a local model or connect a cloud provider with your own key. The agent asks before making changes by default. The standalone narrator works offline with a voice pack, even without a chat model.

## Quick start

Choose one archive for your system. On macOS and Linux, use the folder for your processor.

| macOS | Linux | Windows |
| :---: | :---: | :---: |
| [Download .tar.gz](https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.2.1/hashgentic-v1.2.1-macos.tar.gz) | [Download .tar.gz](https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.2.1/hashgentic-v1.2.1-linux.tar.gz) | [Download .zip](https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.2.1/hashgentic-v1.2.1-windows.zip) |
| Apple silicon or Intel | ARM64 or x86-64 | x86-64 |

The builds are unsigned and macOS builds are unnotarized. See the [release notes](docs/release-notes/v1.2.1.md) for manual installation and verification.

<details>
<summary><b>Install or update from the terminal</b></summary>

The installers download the latest release, check its SHA-256 digest and print the install path. You may need to reopen your terminal.

**macOS and Linux**

```sh
curl -fsSL https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.sh | sh
```

**Windows PowerShell**

```powershell
irm https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.ps1 | iex
```

To uninstall, remove the executable at the printed path. Keep `~/.hashgentic/` to retain your settings and history.

</details>

Open a terminal in your project and run the following command.

```sh
hashgentic -C .
```

Choose a model on first launch. For local work, start [Ollama](https://ollama.com) or LM Studio and select an available model. For cloud work, choose **add your key** under your provider.

> **Release or source?** The v1.2.1 downloads include coding, film export and offline narration. Features marked **main** below require a [source build](#build-from-source).

## Code you can review

> Find out why the cart total changes after a refresh. Reproduce it with a test, show me the patch and run the checkout tests.

HashGentic reads the relevant files and shows the proposed edits. With **Prove with tests** enabled, it checks test-relevant changes using the project runner. Review the command and its result, use `/undo` to reverse an edit, or press `Shift+Tab` to change permissions.

<details>
<summary>See a file change and its test result</summary>

<img src="docs/assets/screen-run.svg" width="100%" alt="HashGentic displays a proposed diff and asks for permission to edit the file.">

<img src="docs/assets/screen-proven.svg" width="100%" alt="The finished run shows the test command and its result.">

The two windows at the top and these examples use sample project data drawn by [the screen renderer](tests/readme_art.rs).

</details>

**On main**, the agent uses a JavaScript project's package manager declaration or lockfile to select its test command. For repository work it gets guidance on inspecting staged changes, preserving unrelated edits and checking CI against the exact commit.

## Motion graphics

> Turn the release into a 15-second film. Start with the finished feature, follow one interaction and end on the release name. Show me the first cut before exporting a vertical version.

**On main**, the agent can consult 16 short filmmaking chapters as it works, from planning the opening shot to checking the final mix.

**Compose.** HashGentic prepares a local canvas page. Use its drawing kit for timed text, layered artwork, easing and camera moves. Compose the vertical version separately so the subject stays legible.

**Review.** Pick stills around the reveal or preview a short frame range. **On main**, a brief and take number can suggest a palette, typography, tempo and camera moves. Sampled frame checks use the image and declared text boxes and effects. Supply expected states for the chosen times to flag the first sampled mismatch, such as a checked item losing its check when a list moves.

**Export.** Choose from 14 presets, including 1080p, 4K, vertical, square, transparent ProRes, WebM and GIF. A supported browser renders frames locally. `ffmpeg` encodes the movie. Add a local WAV for sound, follow progress in the terminal and press `Ctrl+K` to cancel.

## Offline voice

Turn a text file into a mastered **48 kHz, 24-bit stereo WAV**. The Rust engine synthesizes speech locally. Download the pack for your narrator and extract its folders into `~/.hashgentic/voices/`.

| Voice pack | Language and accent |
| --- | --- |
| [US English](https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.2.0/hashgentic-english-voice-pack.zip) | `en-us` US English |
| [Additional voices](https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.2.0/hashgentic-additional-voice-packs.zip) | `en-gb` British English · `es-es` Spanish from Spain · `it-it` Italian |

Save a few lines as `script.txt` and choose a new filename for the audition.

```sh
hashgentic --voice en-us --voice-sample script.txt --voice-output narration.wav
```

The CLI reports loudness and true peak. Mastering targets −14 LUFS with a −1 dBTP ceiling. Match the script language to the chosen voice and check unusual names before the full take.

<details>
<summary>Adjust pace or use a different pack location</summary>

- Pass `--voice-pace 0.95` for a slightly slower read. The range is 0.80 to 1.20.
- Set `HASHGENTIC_VOICE_ROOT` to the parent folder of all voice packs.
- Pass `--voice-pack /path/to/locale-folder` for a single run.

</details>

### Direct the performance on main

The interactive agent asks for the language and accent before synthesis. The CLI requires `--voice`. The narrator adds pauses for questions, ellipses and paragraphs, and softens strong sibilants before mastering.

Keep the script plain for a neutral read. To change delivery, start a line with a cue. It stays active until the next cue.

```text
[curious] Did you see that?
[surprised] Oh! There it is.
[relieved] We made it.
[neutral] Here is what changed.
```

You can also use `[warm]`, `[calm]`, `[excited]`, `[hesitant]`, `[sad]` and `[urgent]`. The cues shape pace, pitch, pauses and level. Pitch changes also affect timbre and duration. Write reactions as spoken words. For laughter or gasps, supply a recording. Reserve square brackets for cues.

## Built in Rust

One compiled executable runs the terminal interface, agent, scene tools and speech engine. The asynchronous event loop keeps the screen responsive while commands run. The crate forbids unsafe Rust in its own code.

<details>
<summary><b>Privacy, permissions and offline use</b></summary>

- **Models.** A cloud provider receives the context sent to it. Use a local model for offline tasks. Web tools need a connection.
- **Credentials.** Saved keys live in `~/.hashgentic/keys.toml` without encryption. You can supply them through the environment instead.
- **Commands.** The sandbox uses macOS system facilities or Linux bubblewrap. Windows has no equivalent sandbox in HashGentic. Review commands and read the [security guide](docs/SECURITY.md).

</details>

<details>
<summary><b>More tools in the terminal</b></summary>

Work with documents, spreadsheets, slides and PDFs. Inspect images, sample video frames with `ffmpeg`, search the web or investigate disk usage. The [user guide](docs/GUIDE.md) covers commands, model setup, themes and connected devices.

</details>

## Build from source

With a current Rust toolchain, install the latest code from `main`.

```sh
cargo install --locked --git https://github.com/Hash-7777/HashGentic-CLI
```

[Architecture](docs/ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md) · [License](LICENSE)

<details>
<summary>Explore the Hash family</summary>

[**HashCortx**](https://github.com/Hash-7777/HashCortX), the AI workspace on your desktop ·
[**HashCerebrum**](https://github.com/Hash-7777/HashCerebrum), medical research with a 3D brain ·
[**HashMeterAi**](https://github.com/Hash-7777/HashMeterAi), an honest meter for your AI usage ·
[**HashNotch**](https://github.com/Hash-7777/HashNotch), the MacBook notch as a live activity island

</details>

<details>
<summary>Star history</summary>

<a href="https://www.star-history.com/?type=date&repos=Hash-7777%2FHashGentic-CLI">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=Hash-7777/HashGentic-CLI&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=Hash-7777/HashGentic-CLI&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=Hash-7777/HashGentic-CLI&type=date&legend=top-left" />
 </picture>
</a>

</details>
