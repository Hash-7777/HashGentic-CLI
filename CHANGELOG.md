# Changelog

## 1.8.0 — 22 December 2026

- Use agent skills: folders with a `SKILL.md` in `.agents/skills` or `skills` in the project, or in `~/.agents/skills`. The model sees their names and descriptions and loads a guide when a task matches or when you name it. `/skills` lists them.
- Keep a loaded guide until last when a long conversation is shortened.
- Know more kinds of source files by their ending when a task names them.
- Tell the model when you decline the internet for a command, so it does not look for another way to install something.
- Run and prove Node projects kept under your home folder on macOS. Sandboxed commands can look up the details of the folders above a project, and still cannot list or read them.
- Keep folders closed to the agent at every permission level: write their paths in `~/.hashgentic/closed-folders`, one a line.
- Harden the command sandbox, the check for commands that only read, and the blocklist.
- Keep the API keys HashGentic reads from the environment out of agent commands. A project test that needs one of them has to get it another way.
- Ask before `git` commands that discard uncommitted work.
- Run commands such as `cat file | shasum` and `make || python3 fallback.py`, which were refused by mistake.
- Return as soon as a command finishes when it leaves a program running in the background, and end everything a command started when it runs out of time or is stopped.
- Keep the project open for a headless task that names a server on your own computer, such as `http://localhost:3000`. A headless run with an empty task, a file in place of a folder or a closed folder stops with a clear message.
- Keep the project open when a task names a source file to change and also holds a web link. Such a task was taken for a web request.
- Let a reply hold code with equal lines. Four equal lines were taken for a model going in circles, and the reply was cut.
- Accept a headless task that begins with a dash, such as a list or pasted output.
- Ask a busy provider again after a short wait, up to four times, in place of ending the task.
- Offer to run a check again with the network when a test needs a server of its own and **Network for commands** is ask. Otherwise say why it cannot run.
- Check Python projects with the runner their tests use, and with the Python that is installed.
- Use your own git name and ignore list in agent commands on macOS.
- Run Node, Python and Ruby installed by a version manager in your home folder on macOS.

## 1.7.1 — 20 December 2026

- Keep typing when a permission question or access question appears: keys stay in the message box, and a key pressed in the first moment after it appears does not answer it.
- Report work as verified only when the project check shows a passing test. A runner that finds no tests leaves the work unverified, and a focused test run no longer replaces the full project check.
- Keep automatic project checks after a new direction skips a waiting question.
- Clear the last passing test count from the footer after a failed test run and after `/new`.
- Read Office, EPUB and ZIP files with updated ZIP and XML libraries. HashGentic now needs Rust 1.89 to build.

## 1.7.0 — 20 December 2026

- Press Ctrl+S to redirect an active reply. Completed edits stay in place. A shell command can finish while the model acknowledges the new direction.
- List queued messages with `/queue`. Cancel the newest with Ctrl+X, remove one by position with `/cancel N` or clear the queue with `/cancel all`.
- Keep local file lookups in the project conversation. Preserve tool results through long conversations even when local models reuse call IDs.
- Give small local models source text without line-number padding, retry malformed or empty replies within limits and flag missing Git checks.
- Respect declined commands during automatic verification. Exclude empty suites and skipped tests from passing counts. Distinguish test reports from requests to edit.
- Run simple shell checks that change back to the current project on macOS without needing to inspect its parent.

## 1.6.5 — 19 December 2026

- Run shell commands and tests in Windows AppContainer. Agent commands follow your permission and network settings. Type `!dir` to try the shell in a selected project.
- Keep project folder permissions intact. Commands run in temporary copies on a mapped drive. HashGentic checks changed files before applying them and protects Git metadata.
- Open quoted paths with spaces, see ordinary drive paths in chat and return to local tools after a web search with a Windows path or media filename.
- New text files default to LF unless the project requests CRLF. Existing files keep their line endings.
- Narrow terminals wrap edit choices and give confirmations priority over shortcuts.

## 1.6.0 — 19 December 2026

- Name a file or folder in chat to work with it directly. The agent asks before opening an additional location. Edit and command permissions still apply.
- Choose whether to save a multi-step project checklist or keep it in memory. Use `/resume` to continue saved work.
- Render a scene in a dedicated folder and use a named narration file without switching projects.

## 1.5.1 — 18 December 2026

- One install command selects your processor. All four offline neural voices are built in.
- Approve project access once per chat before opening a tracker. Use `/web QUERY` to search in a separate conversation and `/project` to return.
- Pass `-C PATH` for local headless work. Project shell commands require the macOS sandbox or Linux bubblewrap. Windows supports file tools without project shell commands.
- Review the pinned checklist and use `/resume` to continue saved work. The agent rechecks earlier results when resuming.

## 1.5.0 — 18 December 2026

- **Choose a model.** Start with a single eligible local model or choose a provider. Small models receive a narrower set of tools for the task.
- **Direct a narrator.** All four offline voices ship in the downloads. Choose a language and accent, then direct the whole take or change delivery line by line.
- **Score the edit.** Write an original cue, place effects at named moments and mix narration with the music. Keep the stems for revisions.
- **Check the cut.** Inspect local video at selected times and review frames around scene changes. The renderer checks for missing helpers and requests approval before installation.

## 1.2.5 — 17 December 2026

- **Direct a voice.** Choose the language and accent before the first take. Use a cue like `[curious]` or `[relieved]` at the start of a line to guide timing. Reset with `[neutral]`. The CLI now requires `--voice` for auditions.
- **Keep reactions together.** Short interjections can flow into the rest of a line. Directed US English softens stress on linked words. The Rust narrator keeps the original playback rate throughout each take.
- **Review a cut.** Ask for a palette and camera moves, consult the filmmaking guide or check expected scene states at selected frames. Frame checks cover the times you specify.
- **Work with the repository.** The agent checks package manager declarations and lockfiles when choosing JavaScript test commands. Git guidance covers reviewing staged changes and matching CI results to a commit.

## 1.2.1 — 17 December 2026

- Display the running version beside HashGentic in the live terminal header.
- Refresh the model picker with Ctrl+R after starting a local model server. Closing the
  terminal uses the selected Ollama model's normal quit cleanup.
- Start on the Desktop when no project is selected. Choose a project with `-C`.
- Scope automatic project tests to relevant edits and explicit requests. Reuse valid test
  results and avoid immediately repeating a failure on an unchanged project.
- Keep source locations in development backtraces while reducing debug data and
  turning off the incremental cache for local development and test builds.
- Publish one app archive each for Linux, macOS, and Windows. Keep all five architecture
  builds, check GitHub's published digest, and support installers for older releases.
- Run the core CI suite on three operating systems and run the complete live Motion suite
  and sandbox checks once on Linux.

## 1.2.0 — 17 December 2026

- Motion prepares timed film pages, reviews stills, previews frame ranges and exports
  versioned video with 14 presets, optional WAV audio and frame progress.
- Offline narration runs inside HashGentic with verified voice packs for US and British
  English, Spanish from Spain and Italian. Pace is adjustable and the WAV is mastered
  at 48 kHz, 24-bit stereo.
- The active checklist and permission level stay visible during long runs, and a
  declined outside-sandbox retry stays declined for that command and folder in the run.

## 1.1.1 — 17 December 2026

- The installers fetch the latest full release (never a test version), find it even when
  GitHub's request limit for a network is used up, and the macOS and Linux one no longer prints
  a harmless download error on the way. The checks now run the real
  one-line install on every system.
- Lighter requests: the tools for the computer and its devices are offered only when the
  conversation is about them (and stay once used), so a coding request carries about a third
  less tool text. Device topics are now recognised by whole words, so a slow test or a log
  message no longer counts as one.
- Installing or removing software on the computer itself (brew, apt, winget, choco, scoop,
  global npm, pip outside a project environment, cargo, gem and others) is asked about every
  time below god mode, while installs inside the project are not. A command that downloads a
  file and then runs it is refused, as piping a download into a shell already was. The
  internet question now knows the installers of every system, also inside chained commands.
  The model is told which installer this computer has and to install inside the project first.

## 1.1.0 — 17 December 2026

- On Windows the model meter waits longer for PowerShell and netstat on a slow or busy machine,
  so the processor and memory graph fills there too.
- Apple TV joins device_control through pyatv: pairing with the PIN the TV shows, info, what
  is playing, power state, apps, opening an app, remote keys, volume, power on and off.
  install_tool offers pyatv (through pipx) with a yes first. Not yet run against a real Apple TV.
- A question's answers wrap instead of being cut at the right edge; on a narrow window each
  answer's note sits under it.
- Files are read and edited as text whether they are stored as UTF-8, UTF-8 with a byte-order
  mark or UTF-16, and written back the same way; a new file takes the line endings the project
  asks for (.gitattributes, .editorconfig, or files like it). On Windows, a file name Windows
  cannot keep is refused with the reason, and a file open in another program is named as such.
  Windows' own read-only commands (findstr, ver, systeminfo, tasklist and others) count as
  reading; Python tests run with the project's own environment, or the py launcher on Windows.
- Windows: full colour in every console; on the old console, whose font has no braille or
  check marks, the spinner and ticks are drawn with plain characters. The checks run on
  Windows 10 and Windows 11 based machines, including every computer check through
  PowerShell and a start of the program itself.
- LG webOS and Samsung TVs join device_control: pairing on the TV screen, info, apps, opening
  apps, keys and volume, and on LG a message on the screen. The connection is encrypted and held
  to the certificate the TV showed when paired. Built to the TVs' published protocols; not yet
  run against a real LG or Samsung TV.
- TVs and streamers on the home network (device_control): a Roku (info, apps, what is playing,
  remote keys, opening apps), a Chromecast or Google TV (info), and an Android TV through adb
  (pairing with the TV's code, info, apps, keys, opening apps, restart). Reading asks nothing,
  keys and apps ask once a session per device, power and restart every time. install_tool
  offers adb with a yes first. /devices lists the devices used and forgets them.
- Guided fixes for your computer from a fixed list (propose_fix): each shows what will change,
  the command, whether a password is needed, the undo and the risk before it runs, and asks in
  manual and auto. Steps that need a password are shown for you to run (admin_handoff). Fixes
  are kept in a local change journal, and undo_fix reverses the newest.
- More commands count as deleting and are asked about every time in auto: removing Time Machine
  snapshots, emptying the Recycle Bin, prune and cleanup commands of package and container
  tools, and a deleting command passed to a shell as text.
- Looks after your computer, read-only: system_facts (overview, storage, network, power,
  Bluetooth, printers, start-up items, disks), storage_map (biggest first, labelled), read_logs
  (system errors, one app, crash reports), network_check, and discover_devices (TVs, speakers,
  printers on the local network). Personal details are hidden before the model sees them.
- /compact works at once when nothing is running: three steps tick off on screen (old command
  output shrunk, older turns summed up, your last request kept whole), then the tokens before
  and after, and the context bar slides down to the new size. During a run it applies at the
  start of your next message, as before.
- Commands answer with a titled block in the conversation (a title, a thin rule, aligned rows
  that wrap) instead of a note that fades: /help, /context, /memory, /status, /drop and /undo.
  /drop on a cloud model says there is nothing to free.
- Only small local models are sent back when an answer shows or describes a change instead of
  making it; larger models are taken at their word.
- Numbered lists past 9 keep the space after the number, and a long item wraps under its text.
- A scroll bar that shows only while you scroll: a gold thumb at the right edge that dims and
  goes a moment after you stop. Click or drag at the right edge to jump. Scrolled up, the
  line under the conversation says how many lines are below.
- Answers in full colour: headings, bold words, code, file names, numbers, bullets and links
  each have their own colour, and code blocks are coloured by meaning (keywords, names,
  text, numbers, comments). Light terminals get darker shades of the same; Plain keeps the
  terminal's own colours.
- Scrolling with a trackpad no longer stutters: the glide steps sixty times a second on its own
  clock, and a turn of the wheel only moves where the view is going.
- The model asks before it keeps a fact about you (god mode excepted), each kept fact shows
  as a step, and `/memory` lists what is kept and forgets one fact or all of them.
- Commands that delete files (rm, rmdir, find -delete, git clean and their Windows forms) are
  asked about every time in auto, and "yes, always" does not carry over to the next one.
- A run that ends by asking you something waits for your answer; a step done by a command
  counts as done.

## 1.0.0 — 16 December 2026

The first release. Everything below is in it.

- The compiler refuses unsafe code anywhere in HashGentic's own source, and the README
  says what being written in Rust gives you.
- On Windows the memory bar has the computer's total memory: PowerShell gets time for its
  first start, and a reading that failed is tried again instead of being kept as zero.
- The installer for macOS and Linux puts `hashgentic` in a folder already on your PATH when
  it can write to one, and otherwise adds its folder to your shell's start-up file once, so
  the command works in a new terminal with nothing else to do.
- Release builds of plain version tags are full releases; a tag with a dash is a pre-release.
- A short README: what it is, a real proven run, a three-step install, pictures and a few
  answers. The full reference (models, files, keys, commands, settings, scripts, security)
  is in docs/GUIDE.md.

- Scrolling glides: the wheel and page keys set where the view goes, and it moves there at
  about 60 frames a second, quick at first and settling softly. The wheel moves one line a
  turn by default (Settings, Look, Scroll speed: gentle, normal or fast).
- When the model ran the tests itself after its last change and they passed, the run shows
  the proven mark with that command, as it does for the tests HashGentic runs.
- The speed reading is written after the answer ends, never inside its last line.
- When the free search page asks to slow down, web search rests for two minutes instead of
  asking again, and the model is told to read pages it knows with fetch_url; the step says
  the search is paused rather than "no results".
- Fetched pages drop the rule lines drawn between table rows and trailing spaces, so a long
  page takes far less of the model's window.

- ctrl+k stops just the command that is running; the run goes on and is told it was stopped,
  with the last line the command printed. A run stopped with esc is noted in the audit log.
- The local model is freed when HashGentic closes (Settings, Model, Free local model on quit).
- Code blocks in answers are shaded as one block, with the language as a quiet label at the
  right of the first line instead of a line of its own.
- The processor and memory readings are tested on Linux, macOS and Windows; on Linux without
  lsof the listening program is found with ss.

- `/drop` frees the local model from memory now (`/drop all`: every model Ollama holds).
- Send now: while a run works, ctrl+s (or `/now`) sends the typed message, or the oldest
  queued one, into the run; it is read at the next step.
- The processor figure is the share of the whole processor (0 to 100%), measured from
  processor time between readings instead of the system's fading average.
- The top line keeps the model and the context bar when the model's name is long: the place
  word, then the bar, then the start of the name give way.
- A running command shows its time and the last line it printed, every second.
- When the sandbox refuses part of a command, the agent is told so, and you are asked whether
  to run it outside the sandbox; internet permission is remembered per program (`curl`),
  not per first word, so compound commands stop asking again.
- An answered question is one short line, no longer repeating the whole command.
- Searches and web addresses keep their start when cut; free web searches are spaced out,
  an empty answer is tried once more, and a page that asks to slow down is reported as such.

- Small local models, hardened by real runs: the files a request names come with it; a
  function or class shown in the answer that a read file defines is made as an edit of that
  file; an answer that only announces or shows a change is sent back to make it; a search
  that finds no text names the files called like it; a reply repeating the same lines is
  stopped part-way and the model told; the instructions name the programs this computer has,
  and a command that is not found is answered with the one that is.
- Proof: only a passing test run counts; a request about tests has them run before the run
  ends even when nothing changed; plain Python test files run with the standard runner; a run
  whose tests still fail says "Not proven". The bottom line shows only passing runs, and no
  "0 tokens" before the first count.

- More tool-call styles from small local models: a json block holding a whole call counts
  wherever it sits in the reply, and a tool's name followed by `key:value` words or by its
  arguments in order (as on a command line) is read inside a code block or ending the reply.

- Tokens a second for every model: live in the bottom line while a reply is written, then
  measured (Ollama's own timing where it gives one); in `--json` as a `speed` event and with
  `-v` as a line.
- Model graphs: while a model on this computer works, the top line shows its processor use
  as a small graph and its memory as a bar against the computer's, with the part in the
  graphics chip from Ollama. Read from the server's own programs (found by its port) with
  the system's tools; Settings, Look, Model graphs turns it off.

- Safety net: a failure while handling a key, a message or a frame is shown as a notice in
  the conversation and the program goes on; a failure inside a run ends that run with the
  reason instead of leaving it working forever, in the terminal and in headless runs; shared
  state recovers after such a failure. Each failure is one line in
  `~/.hashgentic/crash.log` (where in the code, and what it said, with keys hidden).
- Fixed: a search result link with a stray percent sign before letters of another alphabet
  could stop the program.

- A watch over each run: the model is told when it repeats a call or keeps changing one
  file without a passing check; a run that goes on repeating, whose last steps all fail, or
  that reaches 60 steps without progress stops with the reason (100 steps at most), and the
  model then says what is done and what is not instead of ending in silence.
- Cloud requests across the program, helpers included, are capped at 60 a minute and 6 at
  once; a request over the cap waits for a place.

- Local servers besides Ollama and LM Studio are found on the ports they usually take, and
  on any named in `HASHGENTIC_LOCAL_PORTS`; their models appear in /model as
  `local-<port>/<model>`, with the window their server states.

- The harness fits the model's size: a small local model (by Ollama's own figure or its
  name) gets the coding tools, office, web, picture and memory tools only when the request
  speaks of them, and a few plain rules; a greeting is answered without tools; the office
  rules are sent only with the office tools. Cloud and large models get everything.
- DeepSeek and Kimi get their thinking back with the tool work of a turn, as their guides
  ask; Anthropic is sent only its own thinking blocks.

- Tool calls written as text are read in the usual styles local models use (tags, function
  and invoke marks, call lists, language-style calls, JSON under other key names or broken
  by raw line breaks); an unmarked one counts only when it opens or ends the reply. The call
  text is held back from the screen as soon as its line starts, so it never shows as the
  answer. Arguments spelt another usual way, in other capitals, or as text where a number
  belongs are put right before the tool runs, and a plain cat, type, ls or dir is answered
  by the file tools.

- Context management within a chat: the instructions and tools are never cut; output the
  agent has acted on gives way first, then older turns become a record of what they left
  standing (requests, plan, files changed, commands and results, failures), and nothing is
  ever sent past the model's window. It works inside one long task as well as across
  requests, and asks the model for a summary only when there is real discussion to keep.
- Settings, Context, Keep after tidy now takes effect: the newest request, or the newest
  three, stay word for word.

- Ollama is spoken to in its own way: each request carries a window sized to it (in steps,
  within the model's own limit and Settings, Model, Context size) and keeps the model loaded
  for the run, so long conversations no longer lose their instructions; a request that cannot
  fit is refused in words. Models without tool support get the tools in their instructions.
- The context bar uses each model's real window when its provider says it, and counts the
  instructions and tools; servers that report no counts are estimated.

- Permission levels: manual, auto, god mode and plan only, cycled with Shift+Tab. A
  permission question is a list picked with the arrows and enter; `1` `2` `3` and `y` `a` `n`
  still work, and typing starts the "what to do instead" reply. Headless runs take `--god`.
  Settings written with the old level names still read.
- Python's unittest results show as "N passed" like other test runners.
- A quieter run: steps and finished thoughts form one list with no blank line between them,
  thoughts under two seconds take no line (`ctrl+o` still opens them), a command shows its
  first line and how many lines follow, and live thinking keeps to a reading width.
- Word documents: one font throughout, space between paragraphs, padded full-width tables,
  and bullet lists drawn as bullets.
- Typing or pasting a file name with a narrow space in it (as in screenshot names) no longer
  stops the program.
- Headless `-v` labels the thinking, apart from the answer.
- Environment files (`.env`, `.env.local`, `production.env`) are on the blocklist at every
  level, and left out of file lists and searches; templates such as `.env.example` are not.

- Keys and models in one place: the model list has an "add your key" row for every
  provider and the web-search services; the key is typed hidden and its models appear at
  once. `/key` alone opens the list.
- No home-folder warning: HashGentic works wherever it is opened.

- Backup model: `/backup` (or Settings, Model) picks a second model; when the main one is
  not answering, overloaded or rate-limited, the run goes on with it and says so.
- Helpers: with Settings, How it works, Helpers on, the agent can start up to four read-only
  helpers at the same time; each reads, searches and researches, and sends back a report.

- No pretend model any more: the first start opens the model list, and a message sent
  before a model is picked waits and goes as soon as one is.
- Headless runs: `hashgentic -p "task"` with `--model`, `--json`, `--allow-edits`, `--auto`
  and `--verbose`, for scripts and other tools.
- Faster turns: one connection to each model service is kept and reused.
- Tool calls that local models write as a tool's name followed by its arguments are
  understood too.
- Context: the system prompt and tools are cached with Anthropic models; when the
  conversation fills up, the older turns are summed up by the model and the newest kept word
  for word (`/compact` does it on request); the model gets a short outline of the project.
- More formats: older and open office formats read through LibreOffice, ZIP listed, EPUB
  read, and `convert_file` turns any office document into another format (Word to PDF,
  Excel to CSV, .doc to .docx).
- New tools: web search (free, or Tavily or Brave with a key), page and PDF fetching from
  public addresses only, PDFs read and made from styled pages, pictures shown to vision
  models (by `@` or by the agent), video read as frames with ffmpeg, pictures made with an
  OpenAI key, delete and move with undo, fuzzy file finding, where a name is defined and
  used, facts kept across conversations, and lessons kept per project.
- Prompt safety: web content and fetched files are marked as data, keys in them hidden,
  and takeover tricks flagged with a warning; unknown addresses are asked about before
  fetching.
- Work in any folder: the agent asks once for a folder outside the project, then works there
  like in the project, sandbox included; commands can run in any allowed folder.
- Any model: `/endpoint <name> <url> [key]` adds any OpenAI-style server, any model id can
  be typed into the list, and models used before come first.

### Earlier in 1.0.0: the agent

- Local models through Ollama and LM Studio, and cloud models with your own key
  (OpenAI, Anthropic, Google Gemini, OpenRouter, Groq, DeepSeek, Mistral, Moonshot,
  Cerebras, xAI). Answers, thinking and tool calls stream; model lists come from each
  provider. `/model` picks, `/key` saves a key.
- File tools under the permission level: read, list, find, search, edit, write, run.
  A file changes only after it was read and if it has not changed since; `/undo` puts a
  run's changes back.
- Word, Excel and PowerPoint: read documents, workbooks (with every formula) and decks;
  write workbooks with formulas, number formats, frozen headers and charts; edit a
  workbook's cells and keep its formatting; check formula results with LibreOffice;
  write documents and decks.
- Proof by the project's own tests after a change, with failures sent back to fix.
- The blocklist of private places and destructive commands, and the audit log.
- The sandbox for the agent's commands: macOS sandbox and Linux bubblewrap. Writes only in
  the project, temporary folders and build caches; git hooks and config closed; private
  places closed; network off, ask or on. Without a sandbox, every command is asked first.
- Tool calls written as text by local models are understood.

### Earlier in 1.0.0: the screen

The first preview: the whole terminal screen on a pretend model, which plays a scripted
run and changes no files.

- A top line with the model, a context bar and the permission level.
- Thinking streamed live in italics with a timer, folded to one line when done;
  `ctrl+o` opens all of it.
- A plan, steps, changes as added and removed lines, a one-key permission question
  (`y`, `a`, `n` with a reason) and questions with numbered answers.
- A message box with history, search (`ctrl+r`), text prediction from past messages,
  `/` commands, `@` files and `!` commands of your own.
- Queued messages while a run works, stop with `esc`, go back to an earlier message with
  `esc esc`.
- `/settings`: six sections, saved to `~/.hashgentic/settings.toml`.
- Full screen or terminal scroll, flicker-free frames, mouse wheel scrolling that never
  moves what you are reading.
- Five themes (Gold, Ivory, Slate, Forest, Plain) and three styles of lines and marks.
- Notch alerts on macOS when a run finishes or needs you.
- Pictures of every screen at several widths as tests; README pictures drawn from the
  real screen.
