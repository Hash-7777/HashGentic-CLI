# Architecture

One Rust binary, `hashgentic`. No runtime to install, the same code on Linux, macOS and
Windows.

```
main.rs        the terminal: raw mode, full screen or terminal scroll, the frame loop
app.rs         all state and every key, command and agent event that changes it
ui.rs          drawing: top line, conversation, message box, lists, settings screen
transcript.rs  the conversation as cells; each cell draws itself into lines
composer.rs    the message box: editing, history, caret layout
predict.rs     text prediction from past messages
merge.rs       a change a small model wrote in its answer, made as an edit of the file it read
host.rs        which programs this computer has, by name, for the instructions and not-found hints
menu.rs        the / command list and the @ file list
settings.rs    every setting, its choices, the settings file
agent.rs       the events an agent sends and the replies it waits for
fit.rs         the harness fitted to the model's size: tools by request, plain rules, no tools for a greeting
harness.rs     the real agent: system prompt, tools, permission, proof by tests, audit
model.rs       local and cloud models, streaming answers, thinking and tool calls
calls.rs       tool calls written as text in the usual styles; arguments put right; cat and ls
               answered by the file tools
context.rs     what the model is sent of a long conversation: older output, the record
policy.rs      when a run is told to change course, and when it stops
monitor.rs     a local model's processor and memory use, read from the system while it works
ollama.rs      Ollama in its own way: window size per request, keep loaded, what a model supports
window.rs      token counts of a request and the window a local model is given
keys.rs        cloud keys from the environment or ~/.hashgentic/keys.toml
tools.rs       reading, finding, searching and changing files; read-before-change; undo
diff.rs        line diffs of a change
office.rs      Word, Excel and PowerPoint: read, write, edit cells, check formulas
motion/        timed film frames, video encoding, audio mastering and local narration
denylist.rs    the blocklist of private places and destructive commands
sandbox.rs     the fence around the agent's commands: macOS sandbox, Linux bubblewrap, Windows AppContainer
shell.rs       your own ! commands
store.rs       past messages on disk
secrets.rs     key shapes, so a key is never kept
md.rs          formatted answers
wrap.rs        wrapping and cutting by display width
theme.rs       themes and mark styles, with 256-colour and plain fallbacks
notch.rs       short alerts for a Mac notch alert app
clipboard.rs   copy and bell through the terminal
```

## How a frame is made

1. Keys, pasted text, the mouse and agent events arrive on one loop (`main.rs`).
2. Each changes the state in `App` and marks it dirty. Events already waiting are taken
   together, so a fast stream costs one frame, not one per word.
3. A frame is drawn only when something changed, or a few times a second while something
   on screen moves with time (the thinking timer, the gentle beat).
4. The frame is sent between the terminal's begin and end of a synchronized update, so the
   terminal shows it whole: no tearing, no flicker. The drawing library sends only the
   cells that changed since the last frame.

## The conversation

The conversation is a list of cells: a message, thinking, an answer, a plan, a step, a
change, a permission question, a question, a proven mark, a command's output, a notice.
A finished cell keeps the lines it last drew for a width and view, so scrolling a long
conversation copies lines already made. A cell that still changes (live thinking, a
running step, an open question) is drawn fresh each frame.

Scrolling counts lines from the bottom. While you read higher up, new lines arriving below
move the count with them, so what you are reading stays still, and the key line says how
many lines are below.

In terminal scroll mode, a finished cell is printed once into the terminal's own history
above a small live area, and the live area keeps only what still changes and the message
box.

## Film and narration

The film tools prepare the film directory and capture its local page using a dedicated
browser profile. A preview can encode a frame range. The encoder reports completed
frames and uses FFmpeg for movies. When FFmpeg is absent, silent GIF and PNG exports use the Rust image encoder. The run shows the
current checklist item and completion count while the plan is active.

The release workflow verifies four narrator data sets and embeds them in one executable per processor.
Before building a distributable, run `python3 scripts/prepare-voices.py target/narrators` and set `HASHGENTIC_BUNDLE_VOICES=target/narrators` for `cargo build --release --locked`.
The build script `scripts/prepare-voices.py` keeps tensors below 4,096 values at full precision.
For larger tensors it stores a signed byte per weight and a scale per block of up to 64 values.
At narration time the Rust engine checks the selected data against pinned digests and decodes
directly into tensors. It runs locally without extracting files or downloading models.
Use `--voice-credits` for attribution. The voice
engine normalizes text for the requested locale. Its audio pass resamples to 48 kHz,
sets loudness and limits true peaks before writing a 24-bit stereo WAV.

## The agent boundary

The screen only reads `AgentEvent`s and answers with `Reply`s (`agent.rs`), which the
agent in `harness.rs` sends and waits for. The screen never calls the agent directly.

## A run of the real agent

1. Interactive runs start with the conversation and task tools. `access.rs` matches
   named paths in the user's request without listing files. The harness checks each
   new location and requests any extra access in chat. The first project folder
   enables project instructions when configured. Interactive runs skip the automatic
   file inventory. Web-only turns have separate history and no local tools.
2. It streams its thinking, its answer and its tool calls. Each call goes through the
   permission level and the blocklist; a change is prepared, shown as a diff, approved,
   then written with its old bytes kept for undo.
3. Tool results go back to the model, and the loop repeats until it answers without a
   tool call. A watch over the steps (`policy.rs`) tells the model when it repeats a call
   or keeps changing one file without a passing check, and stops a run that goes on
   repeating or whose last six steps all failed. At 60 tool steps it checks for recent
   progress and continues up to 100 while progress lasts. For a detected change request
   or after a tracked edit, a file change or the first positive count from a successful direct
   project test per revision counts. Output from a pipeline earns no test credit. New successful calls can also extend exploration. Plan updates
   alone never extend a run. A tracked change starts a fresh repeat count for commands.
   A stopped run is asked once more, without tools, to say what is done.
   Cloud requests across the program are capped at 60 a minute and 6 at once. A provider
   that answers too busy before any text arrived is asked again up to four times.
   A skill (`skills.rs`) is listed by name and description. Its guide loads only when the
   model calls for it, and is the last tool output to give way in a long conversation.
4. When **Prove with tests** is on, test-relevant project changes and explicit test requests
   use the local project's runner. Document and media changes alone skip the suite. Test
   fixtures still count as test-relevant. The agent reuses a recognized full project test result
   after the latest relevant change, including a verbose or quiet Python unittest run. A run
   narrowed to a test name or target earns credit for itself but never replaces the full check.
   A failed automatic check after a code edit can prompt a fix twice at most. A request
   to run tests alone does not trigger that repair prompt. Declining a command suppresses
   automatic proof for that run; a question skipped for a new direction does not. A check
   counts as proof only when its output shows at least one passing test, so a runner that
   exits cleanly after finding no tests leaves the work unverified.
5. When the request (instructions, tools and conversation, counted at 3.2 characters a
   token) nears the **Tidy up at** point of the model's window (its provider's figure, or
   Context size when it gives none; a local model's never above Context size; never past
   the window less the answer's room), the conversation gives way around the instructions
   and tools, which are never cut (`context.rs`). Tool results match calls within the same assistant
   turn, even when local servers reuse IDs. First, output the agent has acted on
   (all but its newest two steps) becomes one line saying what it was, long text already
   written into files is not repeated, and old pictures are not sent again; then older
   turns become a record of what they left standing (every request, the plan, files
   changed, commands and how they ended, failures, pages fetched, files read), worked out
   from the messages, with the model's own summary beside it when those turns hold real
   discussion. The cut falls where a person's message starts, or before an older step in
   one long request, which is then kept word for word. Last, a newest result too large
   for the window keeps its start and end. With Anthropic models the system prompt, the
   tools and the conversation so far are marked for the provider's cache.

## Tests

- Unit tests next to the code: prediction, key shapes, wrapping, editing, the settings
  file, file matching, the shell runner.
- `tests/screens.rs`: pictures of every screen at widths from 30 to 140 columns, and a
  check that no line is ever wider than the window.
- `tests/readme_art.rs` (run on purpose): draws the README pictures from the real screen
  buffer.
