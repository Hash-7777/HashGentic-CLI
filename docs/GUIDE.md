# The HashGentic guide

Everything the [README](../README.md) leaves out: what it does in full, models, files, keys, commands, settings, the two screen modes, scripts and security.

## Everything it does

- **Your models.** Local models through Ollama or LM Studio, so nothing leaves your
  computer, or a cloud model with your own key. `/model` lists what is in reach.
- **Proven, not promised.** A change is not done when the model says so. It is done when
  your own tests pass after it, and the run says which ones did.
- **You stay in charge.** It asks before every change by default: pick yes, yes and stop
  asking, or no with the arrows and enter (or `1` `2` `3`, `y` `a` `n`), and type what to
  do instead. Shift+Tab moves between four levels: manual asks before every change and
  command; auto works on its own inside your folders and asks for anything new, and every
  time before deleting files for good or installing software on the computer; god mode still asks for
  helpers and recognized system package changes; plan only prevents agent edits. Interactive chats still maintain the local checklist.
- **Thinking you can read.** Its thinking streams live in quiet italics with a timer, then
  folds to one line among the steps; a moment's thought takes no line at all. `ctrl+o`
  opens all of it, any time.
- **Looks after your computer.** Ask what is taking space, why an app keeps crashing, whether the
  internet works, or which devices are on your Wi-Fi: it reads the system's own facts, logs and
  network, read-only, labels what the system can rebuild apart from your own files, and suggests
  the least invasive fix first. Personal details are hidden before anything reaches the model.
  Fixes come from a fixed list and show what will change and how to undo it before they run; a
  step that needs your password is shown for you to run yourself, never run for you.
  It can also use a Roku, a Chromecast or Google TV, an LG or Samsung TV, an Apple TV, or an Android
  TV on your home network: read its state, press remote keys, open apps (LG and Samsung TVs ask you to allow
  it on their screen the first time); `/devices` lists the ones used and forgets them.
- **Answers in colour.** Headings, bold words, code, file names, numbers and links each have
  their own colour, and code blocks are coloured by meaning, so an answer reads at a glance.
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
- **Remembers, with your yes.** Facts you want kept everywhere, and lessons about each project
  for the next conversation, on this computer only. Before it keeps a fact about you it asks
  (god mode excepted), and each one shows as a step; `/memory` lists them and
  `/memory forget 2`, `/memory forget <name>` or `/memory forget all` removes them.
- **Word, Excel and PowerPoint.** It reads documents, workbooks and decks, with every
  formula shown; makes workbooks with real formulas, number formats and charts; edits a
  workbook's cells while keeping its formatting; checks every formula's result with
  LibreOffice when it is installed; and writes documents and decks.
- **Work across locations.** Name the files or folders needed for your task.
  The agent asks before expanding access beyond those locations.
- **Careful with your files.** It changes a file only after reading it, refuses one that
  changed since, never touches private or system places, and `/undo` puts the last run's
  changes back.
- **Smooth on any machine.** One small Rust binary. It draws only what changed and sends
  each frame to the terminal in one piece, so a fast stream never flickers.
- **Yours, on your computer.** No account, no telemetry. Settings and past messages live in
  `~/.hashgentic/`, readable by you only.

## Project checklist

Start with a task. Name a file to use it individually or a folder to include its contents.
The agent can ask for additional access as it works. Use `-C PATH` or `/project PATH` to
select a folder directly. The first folder stays the base for relative paths. Use `/new`
to reset access. The home directory and private development checkout stay closed.
See [project access](PROJECTS.md) for examples.

### Keep a folder closed

To keep the agent out of a folder at every permission level, write its full path on a
line of its own in `~/.hashgentic/closed-folders`:

```text
# Closed to HashGentic
~/Documents/Private notes
```

The file is read when HashGentic starts, so restart after a change. A listed folder that
is not found is reported. HashGentic does not start while a line is not a full path to a
folder. The agent cannot open or change this file.

Use `/web QUERY` to search with separate history and no local tools. Recognized web
searches switch to this mode automatically. Name a local file or use `/project` to
return to project work.

When the agent offers to save a multi-step checklist, choose **Save progress** to open
or create `HashGentic tracker.md` in the first project folder. **Keep in memory** skips
saving. You can also open or create the tracker with `/tracker`. The pinned checklist shows completed
`[x]`, active `[>]` and waiting `[ ]` items. It follows the active item in a short window.
With tracking enabled the terminal saves checklist updates. Without a plan,
tracked edits can supply a list of changed files. An automatic **Changed** item records a successful write.
Model-written checklists describe the model's assessment. The terminal rejects an
all-done update while the latest recorded project check is failing or reports zero
passes. Look for the separate project test result and review the diff.

After reopening, use `/tracker` to inspect the full current plan locally. Type `/resume` to send its current items,
recorded project paths and check status to the selected model with a request to recheck
the work. The tracker saves local SHA-256 fingerprints of eligible edited files. Both commands
compare the recorded paths again. Changed or unverifiable files invalidate the displayed
passing result. The fingerprints stay local. Checks cover up to 256 paths, 4 MiB each
and 32 MiB total. Untracked paths and shell-only edits elsewhere remain outside this
comparison. Resuming clears the saved pass until the new run reports a fresh result.
When three new paths change during a larger interactive task with an open checklist,
the next model request includes a reminder to update the plan. No extra review call
is needed for the reminder. Previous plans remain in the file. A new task can start a fresh section.
A tracker is a local note, not a backup of files, shell actions, approvals or chat history.
Headless runs skip it. Resume accepts up to 16,000 bytes of current progress. The local file limit is 512 KiB. If another chat changes the file, updates pause until you reopen.

## Skills

A skill is a folder with a `SKILL.md` that teaches one kind of work: a language, a
tool, a house style. HashGentic reads the open format, so skills made for other
agents work as they are.

| Place | For |
|---|---|
| `.agents/skills/NAME/` or `skills/NAME/` in the project | that project |
| `~/.agents/skills/NAME/` | every project |

The model sees the name and description of each skill, and loads the guide when a
task matches. Name one to be sure, like `use $film-style for the intro`. A project's
skill wins over one of yours with the same name. `/skills` lists what is there.

Try one in a project:

```text
skills/house-style/SKILL.md

---
name: house-style
description: How we write and test code here
---
Every function gets a one-line docstring and a unittest.
```

Then ask `Bring cart.py in line. Use $house-style.`

A skill is often written by others, so read one before you add it. Its guide is text for
the model: commands and changes that follow from it ask, run in the sandbox and meet
the blocklist like any other. On Windows, keep a skill with scripts inside the
project, since commands there see only the project's folders.

## How coding runs scale

A short change can go straight to the edit and check. A change request with three distinct
recognized filenames, three bullet points or an explicit broad scope can start with milestone
guidance. Three tracked paths or a three-item checklist also trigger it as work grows.
Small models and short context windows get shorter instructions. The agent can ask the
model once to reconcile an unfinished checklist after edits. Checklist marks are self-reported.
Larger edits also show the count of tracked paths and the latest project check status,
even without a checklist. A repeated failure with identical output favors changing approach
on the next repair prompt. The comparison stays in memory for this run.

**Fit to the model** selects light, focused or full tool sets. Auto uses available size
information, including size labels on hosted models. Below 4B it uses light, from 4B to
below 15B focused, and from 15B full. Unknown local sizes default to focused and unknown
hosted sizes to full. A backup model gets its own fit. Interactive chat reads task files on demand. Small local models in headless project runs can preload named files.

Small local models make one tool call at a time so they can use the actual result
before planning the next call. They see source lines without a line-number margin.
If a small model proposes changing an unread file in an approved project, the
harness can discard the proposal and read the file first. The next edit still
requires an exact match and follows the usual approval settings.
For multi-file tasks the review prompt distinguishes
files edited by the file tools from filenames merely mentioned in the request.
When an explicit Git status or diff check is missing, the terminal can remind the
model once. A warning means a standalone check remains unverified. Check the command
output before relying on a model's summary.

**Second look** requests one final review after tracked edits. By default it applies to
larger tasks. Choose always or off to override it. This is a request to the same model,
not independent verification. A large change with a failed project test can receive up to
two repair prompts in addition to normal test handling. The 100-step ceiling still applies.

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
  speaks of them) and a few plain rules; a greeting gets no tools at all. Named files are included whole within the preload budget
  (4,096 bytes for tiny models and 8,000 for small ones). Larger files remain accessible
  through `read_file`. A change it writes in its answer instead of making it is made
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
- **Cloud:** open `/model`, pick a provider's
  **add your key** row and paste the key; its models appear in the same list. Keys from the
  environment (`OPENAI_API_KEY` and the like) work too. Also
  Anthropic, Google Gemini, OpenRouter, Groq, DeepSeek, Mistral, Moonshot, Cerebras and xAI.
  The model list comes from each provider, so it is never out of date. `/model` asks
  only the providers you gave a key to; your conversation goes only to the one you picked.
  Press `Ctrl+R` in the picker after starting a local server to refresh the model list.


## Headless, for scripts

```bash
hashgentic -C /path/to/your-project -p "add a test for the date parser" -m ollama/qwen2.5-coder:7b --auto
```

Headless project access requires an explicit `-C`, at every permission level. Direct narration paths still resolve from the launch directory by default.

The answer goes to standard output, steps to standard error; `--json` prints every event
as a JSON line. Nobody is there to answer a question, so by default anything that would be
asked is refused and the agent is told why; `--auto` lets it change files and run commands
in the project (`--allow-edits` is the same), `--god` still respects the project boundary. The blocklist
applies as always. Exit
codes: 0 done, 1 stopped on an error, 2 could not start.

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
| `ctrl+s` | steer the active run using the draft, or the oldest queued message if the box is empty |
| `ctrl+x` | cancel the newest queued message and keep the current run going |
| `ctrl+k` | while it works: stop just the command that is running; the run goes on |
| `ctrl+o` | read all thinking, or fold it again |
| `ctrl+r` | search your past messages |
| `up`, `down` | past messages; scroll at the edges |
| `tab`, `right` | take the faint prediction |
| `page up`, `page down`, wheel | scroll, gliding to the line; new lines below never move what you are reading |
| click or drag at the right edge | jump through the conversation; the scroll bar shows while it moves |
| `ctrl+c` | stop, clear, or twice to leave |
| `@` | add a file from the project, by a few letters of its name |
| `!` | run your own command, like `!git status` |
| `?` | all keys and commands |

### Change direction while a task runs

Press Enter to queue a follow-up. Type `/queue` to see its position. Use `/cancel 2`
to remove the second waiting message, `/cancel` to remove the newest or
`/cancel all` to clear the queue. Canceled drafts can still appear in local input history.

Use Ctrl+S to redirect a reply in progress. HashGentic keeps completed work,
discards unfinished tool calls and skips unanswered approval prompts. To send the
oldest waiting message, use `/now`. Web and project requests stay separate.

An active shell command keeps running. The selected model can make a brief
tool-free acknowledgment while the command runs. This can use one extra model
request. The next working turn gets both the new direction and the actual result.
Use Ctrl+K to stop the command. Other tools can finish their current operation
before the next turn. During manual compaction, use Enter to queue.

## Commands

`/help` `/settings` `/model` `/backup` `/key` `/endpoint` `/thinking` `/permissions` `/plan` `/context` `/rewind`
`/compact` `/now` `/queue` `/cancel` `/memory` `/skills` `/devices` `/drop` `/undo` `/copy` `/history` `/clear` `/status` `/quit`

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

## Two ways to see it

- **Full screen** (default): the conversation scrolls inside the window, the message box
  stays put, and the wheel scrolls.
- **Terminal scroll** (`hashgentic --inline`): finished parts go into your terminal's own
  history, so you can scroll and select them as usual. A terminal that cannot say where
  its cursor is gets full screen instead.

## Security, stated plainly

- **You approve changes.** By default (manual) every agent file change and every command that
  does more than read waits for your yes. Plan only prevents agent edits. Opted-in tracker updates still run. Auto works on its own
  inside your folders and asks before expanding beyond named locations, an unknown web address or a change
  outside, and every time before a command deletes files for good or installs or removes
  software on the computer (installs inside the project, like npm install, do not ask). A
  command that downloads a file and runs it is refused at every level. God mode still asks for helpers and recognized system package changes. It asks before expanding access, runs commands with the internet open and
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
  and the internet is closed unless you allow it (Network: off, ask or on). Project commands require a working sandbox,
  including commands you enter with `!`. Shell commands start in the project by default.
  On macOS, a simple `cd` back to the current folder before `&&` can use `cd -P`
  so the shell does not need to inspect the parent folder.
  [Windows](PROJECTS.md#work-on-windows) runs
  cmd.exe in an AppContainer with an isolated project copy. If a sandbox is unavailable,
  the built-in file tools remain available.
- **Audit log.** Every permission question and its answer, every command and every
  written file is a line in
  `~/.hashgentic/audit.log` on your computer. An unexpected failure is caught where it
  happens, shown as a notice, and noted in `~/.hashgentic/crash.log`.
- **What it is not, yet:** keys saved with `/key` are plain text in
  `~/.hashgentic/keys.toml`, with your profile permissions on Windows and owner-only permissions on macOS and Linux.
  The build is unsigned.

Every line above points at code in [SECURITY.md](SECURITY.md).

## Building and checking

```bash
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
```

`cargo test` includes pictures of every screen at several widths
([`tests/screens.rs`](../tests/screens.rs)); a change to how anything is drawn shows up as a
changed picture. [Architecture](ARCHITECTURE.md) · [Security](SECURITY.md) · [Contributing](../CONTRIBUTING.md) · [Changelog](../CHANGELOG.md)
