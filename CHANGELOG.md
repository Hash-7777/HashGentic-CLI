# Changelog

## Unreleased — the screen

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
