# Security

HashGentic will run on your machine with your files, your shell and, if you choose, your
API keys. This page says what protects you today and what does not exist yet. Every line
points at the code that makes it true.

## Today: the screen preview

| What | Where |
|---|---|
| The pretend model changes no files and sends nothing anywhere. It only plays a scripted run. | `src/demo.rs` |
| The screen opens no network connection. | no networking crate in `Cargo.toml` |
| `!` commands are yours: they run in the project folder with the system shell (`sh -c`, or `cmd /C` on Windows), with input closed, output capped at 256 KB per stream, and are ended after 120 seconds. | `src/shell.rs` |
| `@` lists project files only: it does not follow links, and skips version control, build output and dependency folders. | `src/menu.rs` |
| Past messages are kept only in `~/.hashgentic/messages.json`, readable by you only on Linux and macOS. A message that looks like it holds a key is never kept. Turning off **Learn from my messages** deletes the file. | `src/store.rs`, `src/secrets.rs`, `src/predict.rs` |
| Settings are written whole through a temporary file, readable by you only on Linux and macOS. | `src/settings.rs` |
| Notch alerts write one record (an icon and a title, never content) to `~/.hashnotch/activities.json` on macOS only, replacing only HashGentic's own record. Off in Look. | `src/notch.rs` |
| Copy (`/copy`) goes through the terminal's own clipboard sequence; no helper program is started. | `src/clipboard.rs` |

On Windows, the files in `~/.hashgentic/` take the permissions of your user folder.

## Not here yet

These arrive with the real agent and are not in this preview:

- the sandbox that fences the agent's own commands into the project, with the network off
  by default;
- the blocklist of private folders (keys, credentials, system folders) for every file and
  command the agent touches;
- the audit log of every permission decision;
- storage for cloud API keys.

The settings for them already exist on the Permissions screen, so the choice is waiting
for you; they do nothing until the agent that uses them ships.

## Reporting a problem

Open a private security advisory on the repository rather than a public issue.
