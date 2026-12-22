# Headless HashGentic and JSON events

Use `-p` for a single request with an already configured model. Pass `-C` explicitly to select the project. Without a folder the model has no project tools. Headless runs skip the interactive tracker.

```sh
hashgentic -C . -p "Read the parser tests and identify missing input cases."
hashgentic -C . --json -p "Explain how checkout totals are calculated."
```

Without `--json`, the answer goes to standard output and progress goes to standard error. With `--json`, parse one JSON object per line. Avoid logging raw responses from private projects.

| Event type | Useful fields |
| --- | --- |
| `step_start` | `id`, `kind`, `target` |
| `step_end` | `id`, `ok`, `detail` |
| `diff` | `path`, `added`, `removed` |
| `proven` | `text` with the reported check |
| `done` | `seconds` |

Exit codes are `0` for completion, `1` for a run error and `2` for startup failure, such as an empty task, a missing folder or a closed one. A stopped run ends with `130` after Ctrl+C or `143` when the system ends it, and takes the commands it started with it. Check test results independently before accepting changes. A completed response can report an unresolved task.

## Permissions in scripts

A provider that is too busy is asked again after 2, 5, 10 and 20 seconds. An empty balance ends the run at once.

Unanswered approvals are declined. Use `--auto` only when the job may edit the selected project and run commands. `--allow-edits` selects the same mode. Project shell commands require the macOS sandbox, Linux bubblewrap or Windows AppContainer. Windows commands use cmd.exe and relative paths in an [isolated copy](PROJECTS.md#work-on-windows).

Read the [security guide](SECURITY.md) before automating work.

[HashGentic documentation](README.md) · [Command reference](GUIDE.md#commands) · [Security](SECURITY.md)
