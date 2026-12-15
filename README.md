<div align="center">

<img src="docs/assets/hero.svg" alt="Four HashGentic terminal windows: the settings in the light Ivory theme, a run showing its change and asking Change this file?, a finished run proven by the project's tests, and an Excel task that made a workbook with 41 formulas and 0 errors" width="100%">

# HashGentic CLI

**A local-first coding agent for your terminal.**<br>
It plans, asks before it changes anything, and proves the change with your own tests.

<a href="LICENSE"><img alt="MIT licence" src="https://img.shields.io/badge/licence-MIT-2d333b?style=flat-square"></a>
<img alt="Written in Rust" src="https://img.shields.io/badge/rust-one%20binary-2d333b?style=flat-square">
<img alt="Linux, macOS and Windows" src="https://img.shields.io/badge/linux%20%7C%20macos%20%7C%20windows-2d333b?style=flat-square">
<img alt="No account, no telemetry" src="https://img.shields.io/badge/telemetry-none-2d333b?style=flat-square">
<img alt="Early preview" src="https://img.shields.io/badge/status-early%20preview-a07b3c?style=flat-square">

</div>

> **Where it stands.** An early preview. It works on your files with local models
> (Ollama, LM Studio) or cloud models with your own key, under your permission, and fences
> the agent's commands with the system sandbox on macOS and Linux.

## Why HashGentic

- **Your models.** Local models through Ollama or LM Studio, so nothing leaves your
  computer, or a cloud model with your own key. `/model` lists what is in reach.
- **Proven, not promised.** A change is not done when the model says so. It is done when
  your own tests pass after it, and the run says which ones did.
- **You stay in charge.** It asks before every change by default: pick yes, yes and stop
  asking, or no with the arrows and enter (or `1` `2` `3`, `y` `a` `n`), and type what to
  do instead. Shift+Tab moves between four levels: manual asks before every change and
  command; auto works on its own inside your folders and asks for anything new; god mode
  never asks; plan only changes nothing.
- **Thinking you can read.** Its thinking streams live in quiet italics with a timer, then
  folds to one line among the steps; a moment's thought takes no line at all. `ctrl+o`
  opens all of it, any time.
- **Questions with ready answers.** When a choice is yours, it asks with numbered answers,
  and typing your own is always the last one.
- **Searches and reads the web.** Free web search out of the box (or Tavily or Brave with
  your key), and any public page or PDF read as text, a part at a time. When the free search
  page asks to slow down, search rests for two minutes and the model is told to read pages
  it knows instead.
- **Sees pictures and video.** Screenshots, photos and diagrams are shown to vision models;
  name one with `@` or let it open them. Videos are read as frames when ffmpeg is
  installed. It can also make pictures with your OpenAI key.
- **Makes PDFs.** It writes a styled page and HashGentic lays it out into a PDF; it reads
  PDFs too.
- **Never stuck on one model.** Pick a backup with `/backup`: when the main model cannot be
  reached or is overloaded, the run goes on with the backup and says so.
- **Helpers.** Switch them on and the agent can start up to four read-only helpers that
  research parts of a big task at the same time, then reads their reports.
- **Remembers.** Facts you want kept everywhere, and lessons about each project for the
  next conversation, on this computer only.
- **Word, Excel and PowerPoint.** It reads documents, workbooks and decks, with every
  formula shown; makes workbooks with real formulas, number formats and charts; edits a
  workbook's cells while keeping its formatting; checks every formula's result with
  LibreOffice when it is installed; and writes documents and decks.
- **Works anywhere you say.** Name any folder and it works there too: the first time, it
  asks once; after that the folder is part of the workspace, sandbox included.
- **Careful with your files.** It changes a file only after reading it, refuses one that
  changed since, never touches private or system places, and `/undo` puts the last run's
  changes back.
- **Smooth on any machine.** One small Rust binary. It draws only what changed and sends
  each frame to the terminal in one piece, so a fast stream never flickers.
- **Yours, on your computer.** No account, no telemetry. Settings and past messages live in
  `~/.hashgentic/`, readable by you only.

## See it

<img src="docs/assets/screen-run.svg" alt="A run: the request, the folded thinking, a plan of three parts, two files read, the change as added and removed lines, and the question Change this file? with y, a and n" width="100%">

<img src="docs/assets/screen-proven.svg" alt="A finished run: the file changed, npm test ran with 14 passed, the plan done, a proven mark, the answer, and a faint suggested reply in the message box" width="100%">

<table>
<tr>
<td width="50%"><img src="docs/assets/screen-question.svg" alt="A question with two ready answers and Type my own answer last" width="100%"></td>
<td width="50%"><img src="docs/assets/screen-settings.svg" alt="The settings screen at the Thinking section: thinking effort, show thinking, fold when done, plan first, ask me questions" width="100%"></td>
</tr>
<tr>
<td width="50%"><img src="docs/assets/screen-commands.svg" alt="The command list opened with a slash" width="100%"></td>
<td width="50%"><img src="docs/assets/screen-predict.svg" alt="Text prediction: the rest of a past message shown faint after the caret" width="100%"></td>
</tr>
</table>

Every picture here is drawn from the real screen buffer by
[`tests/readme_art.rs`](tests/readme_art.rs), so the pictures cannot drift from the tool.

## Install

**Linux and macOS:**

```bash
curl -fsSL https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.sh | sh
```

**Windows (PowerShell):**

```powershell
irm https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.ps1 | iex
```

Both download the build for your system from the latest release, check its checksum,
and put `hashgentic` on your path. Or build it yourself with Rust 1.85 or newer:

```bash
cargo install --git https://github.com/Hash-7777/HashGentic-CLI
```

Then, in any project folder:

```bash
hashgentic
```

## Headless, for scripts

```bash
hashgentic -p "add a test for the date parser" -m ollama/qwen2.5-coder:7b --auto
```

The answer goes to standard output, steps to standard error; `--json` prints every event
as a JSON line. Nobody is there to answer a question, so by default anything that would be
asked is refused and the agent is told why; `--auto` lets it change files and run commands
in the project (`--allow-edits` is the same), `--god` never holds it back. The blocklist
applies as always. Exit
codes: 0 done, 1 stopped on an error, 2 could not start.

## Models

- **On this computer:** start Ollama or LM Studio, then `/model` and pick one. Nothing
  leaves your computer. A different address goes in `OLLAMA_HOST` or `LMSTUDIO_URL`.
  Other local servers that answer in the OpenAI style (llama.cpp's server, llamafile,
  vLLM, Jan, KoboldCpp, GPT4All and the like) are found on the ports they usually take;
  more ports go in `HASHGENTIC_LOCAL_PORTS` (for example `9000,9001`).
  Ollama is told how large a window to use for each request, sized to what is sent and kept
  within the model's own limit and Settings, Model, Context size, so the instructions are
  never cut off; a request that cannot fit is refused in words. Tool calls that local
  models write in their text, in any of the usual styles, are understood, and arguments
  spelt another usual way are put right before the tool runs. A small local model is given
  the tools a coding task needs (office, web, picture and memory tools only when the request
  speaks of them) and a few plain rules; a greeting gets no tools at all. The files its request
  names come with the request, a change it writes in its answer instead of making it is made
  for it as an ordinary edit, a reply that keeps repeating itself is stopped, and when the
  request is about tests they are run before the run ends: a claim that they pass is checked,
  and a run that could not make them pass says "Not proven".
- **Speed and cost:** the bottom line shows how many tokens a second the model writes, live
  while it writes and measured after. While a model on this computer works, the top line
  shows its processor use as a share of the whole processor (0 to 100%) with a small graph,
  and its memory as a bar (with what sits in the graphics chip, from Ollama), read from the
  system with nothing installed. `/drop` frees the local model from memory now; `/drop all`
  frees every model Ollama holds; it is freed on quit too (Settings, Model).
- **The context bar** measures against the model's own window when its provider says it,
  and counts the instructions and tools with the conversation. As it fills, the instructions
  and tools stay whole; older output gives way first, then older turns become a record of
  what they left standing, so a long task never overflows the window.
- **Any other server:** `/endpoint <name> <url> [key]` adds any OpenAI-style server, on this
  computer or anywhere; its models appear in `/model` as `<name>/<model>`.
- **Any model id:** type it in the `/model` list, like `openrouter/some-lab/new-model`, and
  it is used as typed.
- **Cloud:** open `/model` (it opens by itself the first time), pick a provider's
  **add your key** row and paste the key; its models appear in the same list. Keys from the
  environment (`OPENAI_API_KEY` and the like) work too. Also
  Anthropic, Google Gemini, OpenRouter, Groq, DeepSeek, Mistral, Moonshot, Cerebras and xAI.
  The model list comes from each provider, so it is never out of date. `/model` asks
  only the providers you gave a key to; your conversation goes only to the one you picked.

## Files it handles

| Reads | Writes |
|---|---|
| any text or code, with line numbers | any text or code, by exact edits or whole files |
| Word, Excel (every formula), PowerPoint, CSV | Word, Excel (formulas, formats, charts), PowerPoint, CSV |
| PDF | PDF, laid out from a styled page |
| older and open formats (.doc, .ppt, .rtf, .odt, .odp) through LibreOffice | any office format to any other through LibreOffice (to PDF, to CSV, .doc to .docx) |
| pictures (png, jpg, gif, webp, bmp), shown to vision models | pictures, with an OpenAI key; charts and diagrams as SVG or by code |
| video, as frames, when ffmpeg is installed | |
| web pages and online PDFs | HTML, SVG, JSON, Markdown and every other text format |
| ZIP (listed) and EPUB (read) | |

## Keys

| Key | What it does |
|---|---|
| `enter` | send; while it works, queue the message for after the run |
| `shift+enter` | new line (also `alt+enter`, `ctrl+j`) |
| `esc` | stop the run, keeping what is done; twice to go back to an earlier message |
| `shift+tab` | permission level: manual, auto, god mode, plan only |
| `ctrl+s` | while it works: send the message (or the oldest queued one) now; it is read at the next step |
| `ctrl+k` | while it works: stop just the command that is running; the run goes on |
| `ctrl+o` | read all thinking, or fold it again |
| `ctrl+r` | search your past messages |
| `up`, `down` | past messages; scroll at the edges |
| `tab`, `right` | take the faint prediction |
| `page up`, `page down`, wheel | scroll, gliding to the line; new lines below never move what you are reading |
| `ctrl+c` | stop, clear, or twice to leave |
| `@` | add a file from the project, by a few letters of its name |
| `!` | run your own command, like `!git status` |
| `?` | all keys and commands |

## Commands

`/help` `/settings` `/model` `/backup` `/key` `/endpoint` `/thinking` `/permissions` `/plan` `/context` `/rewind`
`/compact` `/now` `/drop` `/undo` `/copy` `/history` `/clear` `/status` `/quit`

Type `/` and a few letters; the list narrows as you type.

## Settings

`/settings` opens one screen for everything you can tune, saved to
`~/.hashgentic/settings.toml` (a plain file you can also edit by hand):

| Section | What you set |
|---|---|
| Model | the model, a backup, context size, speed or care |
| Thinking | effort from off to max, how much you see, folding, plan first, how often it asks |
| How it works | fit to the model's size, prove with tests, a second look at big changes, helpers, project notes |
| Permissions | permission level, sandbox, network for commands, audit log |
| Context | when older steps are summed up, what is kept |
| Look | five themes, three styles of lines and marks, full screen or terminal scroll, motion, text prediction, model graphs, key hints, mouse wheel and its speed, notch alerts |

**Themes:** Gold, Ivory (for light terminals), Slate, Forest, and Plain in your
terminal's own colours. **Lines and marks:** thin, double or plain ASCII. The font itself is
your terminal's: choose it in your terminal's settings. Any monospaced font with
box-drawing characters works.

**Notch alerts:** on a Mac with a notch alert app that reads `~/.hashnotch/activities.json`,
HashGentic posts a short alert when a run finishes or needs your yes. Only a title and an
icon, never what you or the model wrote.

The Look settings, the permission level and how thinking is shown work today. The rest
are kept now and take effect with the real agent.

## Two ways to see it

- **Full screen** (default): the conversation scrolls inside the window, the message box
  stays put, and the wheel scrolls.
- **Terminal scroll** (`hashgentic --inline`): finished parts go into your terminal's own
  history, so you can scroll and select them as usual. A terminal that cannot say where
  its cursor is gets full screen instead.

## Security, stated plainly

- **You approve changes.** By default (manual) every file change and every command that
  does more than read waits for your yes. Plan only changes nothing. Auto works on its own
  inside your folders and asks before a new folder, an unknown web address or a change
  outside. God mode never asks: it adds folders, runs commands with the internet open and
  fetches pages on its own; the sandbox still fences commands to your folders, and the
  blocklist still holds.
- **A blocklist compiled into the binary** refuses keys, credentials, environment files
  (`.env`, `.env.local`; templates like `.env.example` stay readable), shell start-up files,
  system folders and HashGentic's own folder, as files or inside commands, and refuses
  destructive commands, at every permission level.
- **Read before change.** A file is changed only after the agent read it and only if it
  has not changed since; the old bytes are kept so `/undo` can put them back.
- **A sandbox around the agent's commands.** On macOS (the system sandbox) and on Linux
  (bubblewrap, when installed) they can write only inside the project, temporary folders and
  build caches; `.git/hooks` and `.git/config` stay closed; private places cannot be read;
  and the internet is closed unless you allow it (Network: off, ask or on). Where there is
  no sandbox (Windows, or Linux without bubblewrap) every command is asked first, even in
  auto. Your own `!` commands are yours and are not fenced.
- **Audit log.** Every permission question and its answer, every command and every
  written file is a line in
  `~/.hashgentic/audit.log` on your computer. An unexpected failure is caught where it
  happens, shown as a notice, and noted in `~/.hashgentic/crash.log`.
- **What it is not, yet:** keys saved with `/key` are plain text in
  `~/.hashgentic/keys.toml`, readable by you only, not encrypted; there is no sandbox on
  Windows; the build is not signed.

Every line above points at code in [docs/SECURITY.md](docs/SECURITY.md).

## Roadmap

1. **The screen** — done.
2. **The agent** — done: local and cloud models, file tools under your permission, Word,
   Excel and PowerPoint, the blocklist, undo and the audit log.
3. **The fence** — done on macOS and Linux; Windows asks before every command.
4. **Release** — signed tags and downloads for all three systems.

## Building and checking

```bash
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
```

`cargo test` includes pictures of every screen at several widths
([`tests/screens.rs`](tests/screens.rs)); a change to how anything is drawn shows up as a
changed picture.

## Licence

MIT. See [LICENSE](LICENSE).
