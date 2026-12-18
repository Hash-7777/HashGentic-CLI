<div align="center">

# HashGentic

**A Rust coding agent for your terminal, with motion graphics and offline voice.**

<a href="https://github.com/Hash-7777/HashGentic-CLI/stargazers"><img alt="Star on GitHub" src="https://img.shields.io/github/stars/Hash-7777/HashGentic-CLI?style=flat-square&amp;color=8b6d2c&amp;labelColor=373e47&amp;logo=github&amp;logoColor=ffffff&amp;label=Star"></a>
<a href="https://github.com/Hash-7777/HashGentic-CLI/releases/latest"><img alt="Download" src="https://img.shields.io/badge/Download-238636?style=flat-square&amp;logo=github&amp;logoColor=ffffff"></a>
<a href="#quick-start"><img alt="Quick start" src="https://img.shields.io/badge/Quick%20start-373e47?style=flat-square&amp;logo=gnubash&amp;logoColor=ffffff"></a>
<a href="docs/GUIDE.md"><img alt="Guide" src="https://img.shields.io/badge/Guide-373e47?style=flat-square&amp;logo=readthedocs&amp;logoColor=ffffff"></a>
<a href="https://github.com/Hash-7777/HashGentic-CLI/issues"><img alt="Issues" src="https://img.shields.io/badge/Issues-373e47?style=flat-square&amp;logo=github&amp;logoColor=ffffff"></a>
<a href="CONTRIBUTING.md"><img alt="Contribute" src="https://img.shields.io/badge/Contribute-373e47?style=flat-square&amp;logo=git&amp;logoColor=ffffff"></a>

<a href="https://github.com/Hash-7777/HashGentic-CLI/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/Hash-7777/HashGentic-CLI?style=flat-square&amp;color=2d333b&amp;labelColor=373e47&amp;label=release"></a>
<a href="https://github.com/Hash-7777/HashGentic-CLI/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Hash-7777/HashGentic-CLI/ci.yml?style=flat-square&amp;labelColor=373e47&amp;logo=githubactions&amp;logoColor=ffffff&amp;branch=main&amp;label=CI"></a>
<a href="https://github.com/Hash-7777/HashGentic-CLI/releases"><img alt="Total downloads" src="https://img.shields.io/github/downloads/Hash-7777/HashGentic-CLI/total?style=flat-square&amp;color=2d333b&amp;labelColor=373e47&amp;logo=github&amp;logoColor=ffffff&amp;label=downloads"></a>
<a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/MIT-2d333b?style=flat-square"></a>
<a href="#built-in-rust"><img alt="Rust" src="https://img.shields.io/badge/Rust-2d333b?style=flat-square&amp;logo=rust&amp;logoColor=ffffff"></a>

<img src="docs/assets/hero.svg" width="100%" alt="Two HashGentic terminal views showing a code change and the voice language and accent picker.">

<a href="#quick-start"><img alt="macOS" src="https://img.shields.io/badge/macOS-2d333b?style=flat-square&amp;logo=apple&amp;logoColor=ffffff"></a>
<a href="#quick-start"><img alt="Linux" src="https://img.shields.io/badge/Linux-2d333b?style=flat-square&amp;logo=linux&amp;logoColor=ffffff"></a>
<a href="https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.5.1/hashgentic-v1.5.1-windows.zip"><img alt="Windows" src="https://img.shields.io/badge/Windows-2d333b?style=flat-square"></a>
<a href="#motion-graphics"><img alt="Motion graphics" src="https://img.shields.io/badge/Motion%20graphics-373e47?style=flat-square&amp;logo=ffmpeg&amp;logoColor=ffffff"></a>
<a href="#offline-voice"><img alt="Offline voice" src="https://img.shields.io/badge/Offline%20voice-373e47?style=flat-square&amp;logo=audiomack&amp;logoColor=ffffff"></a>
<a href="#built-in-rust"><img alt="Built in Rust" src="https://img.shields.io/badge/Built%20in%20Rust-373e47?style=flat-square&amp;logo=rust&amp;logoColor=ffffff"></a>

</div>

Ask HashGentic to fix a bug, turn a release into a motion graphic, or record a voiceover from a script. You can review the code, the frames and the narration in the same project.

Run `hashgentic -C .` to open the current project. Review changes before they land. Use `/model` to switch between local and cloud models.

## Quick start

Choose your processor below or let the macOS and Linux installer select it and check the published SHA-256 digest.

```sh
curl -fsSL https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.sh | sh
```

| macOS | Linux | Windows |
| :---: | :---: | :---: |
| [Apple silicon](https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.5.1/hashgentic-v1.5.1-macos-arm64.tar.gz) · [Intel](https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.5.1/hashgentic-v1.5.1-macos-x86_64.tar.gz) | [ARM64](https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.5.1/hashgentic-v1.5.1-linux-arm64.tar.gz) · [x86-64](https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.5.1/hashgentic-v1.5.1-linux-x86_64.tar.gz) | [Download .zip](https://github.com/Hash-7777/HashGentic-CLI/releases/download/v1.5.1/hashgentic-v1.5.1-windows.zip) |

The [v1.5.1 binaries](docs/release-notes/v1.5.1.md) are unsigned and macOS builds are unnotarized.

### First run

The agent needs a local language model or a cloud API key. On first launch with one eligible local model in Ollama or LM Studio, HashGentic selects it for the session. With multiple choices, pick one from the list.

On small local models, HashGentic limits how much file content it loads up front and selects tools for the task. A voice request gets the narrator without the film editor. Ask for a narrated film and it brings in both.

## Code you can review

Each chat asks before opening a project. Use `/web QUERY` to search without project context.
Approved chats keep a checklist above the prompt and save progress in
`HashGentic tracker.md` in the project folder. Review the saved plan locally and use
`/resume` to share it with the selected model. See [tracker behavior](docs/GUIDE.md#project-checklist)
and [privacy limits](docs/SECURITY.md#project-tracker).

> Find out why the cart total changes after a refresh. Reproduce it with a test, show me the patch and run the checkout tests.

HashGentic reads the relevant files and shows the proposed edits. With **Prove with tests** enabled, it checks test-relevant changes using the project runner. Review the command and its result, use `/undo` to reverse an edit, or press `Shift+Tab` to change permissions.

<details>
<summary>See a file change and its test result</summary>

<img src="docs/assets/screen-run.svg" width="100%" alt="HashGentic displays a proposed diff and asks for permission to edit the file.">

<img src="docs/assets/screen-proven.svg" width="100%" alt="The finished run shows the test command and its result.">

The two windows at the top and these examples use sample project data drawn by [the screen renderer](tests/readme_art.rs).

</details>

The agent uses a JavaScript project's package manager declaration or lockfile to select its test command. For repository work it gets guidance on inspecting staged changes, preserving unrelated edits and checking CI against the exact commit.

## Motion graphics

> Turn the release into a 15-second film. Start with the finished feature, follow one interaction and end on the release name. Show me the first cut before exporting a vertical version.

The agent can consult 22 short filmmaking chapters as it works, from planning the opening shot to checking the final mix.

**Compose.** HashGentic prepares a local canvas page. Use its drawing kit for timed text, layered artwork, easing and camera moves. Compose the vertical version separately so the subject stays legible.

**Review.** Step through declared cuts in groups of three. Check the frame before each cut, the first frame of the new shot and the next frame. Pick stills around the reveal or preview a short frame range. A brief and take number can suggest a palette, typography, tempo and camera moves. Sampled frame checks use the image and declared text boxes and effects. Supply expected states for the chosen times to flag the first sampled mismatch, such as a checked item losing its check when a list moves.

**Export.** Choose from 14 presets, including 1080p, 4K, vertical, square, transparent ProRes, WebM and GIF. A Chromium browser draws frames locally. HashGentic can write GIFs and PNG sequences directly. Movie encoding uses FFmpeg. Add a local WAV for sound, follow progress in the terminal and press `Ctrl+K` to cancel.

When a film needs a missing tool, HashGentic checks for a supported package manager, shows the command and asks permission. It checks for the tool again before continuing. Administrator commands stay in your hands.

### Music and sound design

> Compose an original five-second cue. Let a three-note pluck answer the opening line, then land a low drum on the reveal. Keep the voice clear and give me the individual tracks.

The agent can write an editable score, sync hits to named moments and mix a local narration WAV. Each take gets a new folder with separate stems, a mastered mix and chapter timings. Caption times derived from the script are estimates. The [music guide](src/motion/kit/guide/music.md) includes a playable example.

## Offline voice

The optional data packs provide **US English**, **British English**, **Spanish from Spain** and **Italian**. Narration works offline without a chat model or an account. It writes a **48 kHz, 24-bit stereo WAV**.

Install the packs once with Python 3 and curl. Skip this step for coding and chat.
The setup script checks the published data against pinned digests. It needs a network connection during setup.

```sh
curl -fsSL https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/v1.5.1/scripts/prepare-voices.py -o prepare-voices.py
python3 prepare-voices.py "$HOME/.hashgentic/voices"
```

On Windows, run `py prepare-voices.py "$HOME/.hashgentic/voices"` after downloading the script. If you set `HASHGENTIC_HOME`, use its `voices` subfolder.

Save a few lines as `script.txt` and choose a new filename for the audition.

```sh
hashgentic --voice en-us --voice-sample script.txt --voice-output narration.wav
```

Use `en-gb`, `es-es` or `it-it` to switch narrators. Try `--voice-pace 0.95` for a slower read. Mastering targets −14 LUFS with a −1 dBTP ceiling.

Run `hashgentic --capabilities` to check local media support and `hashgentic --voice-credits` for attribution.

### Direct the performance

The interactive agent asks for the language and accent before synthesis. The four fixed voices support delivery cues. The agent can direct a whole take separately from the spoken script. Voice cloning from a recording is unavailable. The CLI requires `--voice`. The narrator adds pauses for questions, ellipses and paragraphs, and softens strong sibilants before mastering.

Keep the script plain for a neutral read. To change delivery, start a line with a cue. It stays active until the next cue.

```text
[curious] Did you see that?
[surprised] Oh! There it is.
[relieved] We made it.
[neutral] Here is what changed.
```

You can also use `[warm]`, `[calm]`, `[excited]`, `[hesitant]`, `[sad]` and `[urgent]`. For a quick reaction, write `[surprised] Oh! It works!` on one line. Put the next sentence on a separate line to keep the pause after “Oh!”. Directed English reads soften common unstressed words.

Cues guide pacing and pauses during synthesis. Directed US English also adjusts word stress and vowel length. The narrator keeps its own pitch and timbre. Expect subtle shifts in delivery. Write reactions as spoken words. For laughter or gasps, supply a recording. Reserve square brackets for cues.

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
