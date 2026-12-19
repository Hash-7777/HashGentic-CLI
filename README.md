<div align="center">

# HashGentic

**A terminal coding agent written in Rust. Work with a local model or a cloud provider.**

<a href="https://github.com/Hash-7777/HashGentic-CLI/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/Hash-7777/HashGentic-CLI?style=flat-square&amp;color=2d333b&amp;labelColor=373e47&amp;label=release"></a>
<a href="https://github.com/Hash-7777/HashGentic-CLI/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Hash-7777/HashGentic-CLI/ci.yml?style=flat-square&amp;labelColor=373e47&amp;logo=githubactions&amp;logoColor=ffffff&amp;branch=main&amp;label=CI"></a>
<a href="https://github.com/Hash-7777/HashGentic-CLI/releases"><img alt="Total downloads" src="https://img.shields.io/github/downloads/Hash-7777/HashGentic-CLI/total?style=flat-square&amp;color=2d333b&amp;labelColor=373e47&amp;logo=github&amp;logoColor=ffffff&amp;label=downloads"></a>
<a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/MIT-2d333b?style=flat-square"></a>
<a href="#built-in-rust"><img alt="Rust" src="https://img.shields.io/badge/Rust-2d333b?style=flat-square&amp;logo=rust&amp;logoColor=ffffff"></a>

<img src="docs/assets/hero.svg" width="100%" alt="Two HashGentic terminal views showing a code change and the voice language and accent picker.">

[Install](#quick-start) · [Downloads](#downloads) · [Coding](#code-you-can-review) · [Motion graphics](#motion-graphics) · [Offline voice](#offline-voice) · [Documentation](docs/README.md)

</div>

## Quick start

**macOS and Linux**

```sh
curl -fsSL https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.sh | HASHGENTIC_INSTALL_DIR="$HOME/.cargo/bin" sh && export PATH="$HOME/.cargo/bin:$PATH"
```

**Windows PowerShell**

```powershell
irm https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.ps1 | iex
```

Then type `hashgentic` in the same terminal.

If the target is already on your path and reports the same or a newer stable version, the installer skips the archive transfer.

### Downloads

**One processor, four [offline voices](#offline-voice).** The Apple silicon archive measured **81.63 MB** in a local 1.5.1 build, down **84.4%** from 522.69 MB. The older Mac and Linux archives each bundled two executables and two copies of the voice data. Version 1.5.1 ships one executable with compressed neural weights.

| System | Processor | 1.5.0 download | Current archive limit |
| --- | --- | ---: | ---: |
| macOS | Apple silicon | 522.69 MB | < 100.67 MB |
| macOS | Intel | 522.69 MB | < 100.67 MB |
| Linux | x86-64 | 521.22 MB | < 100.67 MB |
| Linux | ARM64 | 521.22 MB | < 100.67 MB |
| Windows | x86-64 | 261.30 MB | < 100.67 MB |

The [packaging check](scripts/bundle-release.py) caps each archive at 96 MiB. Sizes above use decimal MB. The installer follows the [latest published release](https://github.com/Hash-7777/HashGentic-CLI/releases/latest). If it prints `v1.5.0`, the larger download still applies.

Unsure which Mac you have? Open **About This Mac** and look for **Chip** or **Processor**. On Linux, run `uname -m`. Choose ARM64 for `aarch64`.

The binaries are unsigned and macOS builds are unnotarized. See the [release notes](docs/release-notes/v1.6.5.md) for manual installation.

### First chat

Run `hashgentic` for chat or `hashgentic -C .` in a project folder. Choose a model with `/model`. A cloud provider receives the context you share. For offline work, choose a local model.

| To do this | In the terminal |
| --- | --- |
| Search without project context | `/web QUERY` |
| Work on a file or folder | Name it in chat, or select a folder with `/project PATH` |
| Return from web search | `/project` |
| Open or create a local tracker | `/tracker` |
| Send the plan and recorded paths to the model | `/resume` |
| Start fresh and clear folder access | `/new` |

Try “Read ~/Documents/brief.txt” or “Review the checkout folder on my Desktop.” Naming a file gives the agent access to that file. Naming a folder includes its contents. The agent can ask for additional access in the same chat. For a multi-step project, you can keep the checklist in memory or save it to `HashGentic tracker.md` separately. Review the [tracker behavior](docs/GUIDE.md#project-checklist) and [privacy limits](docs/SECURITY.md#project-tracker).

## Code you can review

> Find out why the cart total changes after a refresh. Reproduce it with a test, show me the patch and run the checkout tests.

Review the proposed diff before accepting an edit in manual mode. With **Prove with tests** enabled, HashGentic runs the project checks after test-relevant edits. Read the result in the terminal and use `/undo` to reverse a file edit.

For longer jobs, follow the checklist above the prompt. The agent adjusts its tools and planning guidance to the task and model. Interactive chat reads task files on demand.

**Project commands** require the macOS sandbox, Linux bubblewrap or Windows AppContainer. On [Windows](docs/PROJECTS.md#work-on-windows), use relative paths in the isolated project copy. Headless project work requires `-C PATH`.

<details>
<summary>See a file change and its test result</summary>

<img src="docs/assets/screen-run.svg" width="100%" alt="HashGentic displays a proposed diff and asks for permission to edit the file.">

<img src="docs/assets/screen-proven.svg" width="100%" alt="The finished run shows the test command and its result.">

The screenshots use sample project data drawn by [the screen renderer](tests/readme_art.rs).

</details>

For scripts, pass the folder explicitly. This example requests a read-only review.

```sh
hashgentic -C . -p "Review the checkout tests and list missing edge cases."
```

## Motion graphics

> Turn the release into a 15-second film. Start with the finished feature, follow one interaction and end on the release name. Show me the first cut before exporting a vertical version.

1. **Compose** the scene on a local canvas. Set the timing for text, artwork and camera moves. Compose the vertical version separately to keep the subject in frame.
2. **Review** the frames before and after each cut. Preview a short range and supply expected states at key times to catch a missing label or a check mark that moves to the wrong row.
3. **Export** with a local Chromium browser. Choose GIF or PNG for silent output. Movie encoding uses FFmpeg. Follow progress in the terminal and press `Ctrl+K` to cancel.

When a film needs a missing tool, HashGentic shows the proposed installation command and asks permission. You run any administrator commands yourself.

### Music and sound design

> Compose an original five-second cue. Let a three-note pluck answer the opening line, then land a low drum on the reveal. Keep the voice clear and give me the individual tracks.

The agent can write an editable score, sync hits to named moments and mix a local narration WAV. Each take gets a new folder with separate stems, a mastered mix and chapter timings. Caption times derived from the script are estimates. The [music guide](src/motion/kit/guide/music.md) includes a playable example.

## Offline voice

The built-in speech engine supports **US English**, **British English**, **Spanish from Spain** and **Italian**. Narration works offline without a chat model or an account. It writes a **48 kHz, 24-bit stereo WAV**.

Save a few lines as `script.txt` and choose a new filename for the audition.

```sh
hashgentic --voice en-us --voice-sample script.txt --voice-output narration.wav
```

Use `en-gb`, `es-es` or `it-it` to switch narrators. Try `--voice-pace 0.95` for a slower read. Mastering targets −14 LUFS with a −1 dBTP ceiling.

Run `hashgentic --capabilities` to check local media support and `hashgentic --voice-credits` for attribution.

<details>
<summary><b>Direct the performance with delivery cues</b></summary>

Keep the script plain for a neutral read. To change delivery, start a line with a cue. It stays active until the next cue.

```text
[curious] Did you see that?
[surprised] Oh! There it is.
[relieved] We made it.
[neutral] Here is what changed.
```

You can also use `[warm]`, `[calm]`, `[excited]`, `[hesitant]`, `[sad]` and `[urgent]`. For a quick reaction, write `[surprised] Oh! It works!` on one line. Put the next sentence on a separate line to keep the pause after “Oh!”. Directed English reads soften common unstressed words.

Cues guide pacing and pauses during synthesis. Directed US English also adjusts word stress and vowel length. The narrator keeps its own pitch and timbre. Expect subtle shifts in delivery. Write reactions as spoken words. For laughter or gasps, supply a recording. Reserve square brackets for cues.

</details>

## Built in Rust

One compiled executable runs the terminal interface, agent, scene tools and speech engine. The asynchronous event loop keeps the screen responsive while commands run. The crate forbids unsafe Rust in its own code.

<details>
<summary><b>Privacy, permissions and offline use</b></summary>

- **Models.** A cloud provider receives the context sent to it. Use a local model for offline tasks. Web tools need a connection.
- **Credentials.** Saved keys live in `~/.hashgentic/keys.toml` without encryption. You can supply them through the environment instead.
- **Commands.** Review commands before approval. See the [security guide](docs/SECURITY.md).

</details>

<details>
<summary><b>More tools in the terminal</b></summary>

Work with documents, spreadsheets, slides and PDFs. Inspect images, request up to twelve video timestamps per read with FFmpeg, search the web or investigate disk usage. The [user guide](docs/GUIDE.md) covers commands, model setup, themes and connected devices.

</details>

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
