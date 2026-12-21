# Security

HashGentic runs on your machine with your files, your shell and, if you choose, your
API keys. This page says what protects you and what does not exist yet. Every line points
at the code that makes it true.

## Project tracker

Interactive chat opens or creates `HashGentic tracker.md` only when you choose to save progress
or request it with `/tracker`. Use `/resume` to continue an existing plan. Once enabled, updates continue even in plan mode. This local bookkeeping is separate from agent edit permissions. In a standard Git
checkout the terminal checks for tracked files and adds a private ignore rule under
`.git/info/exclude` if needed. It skips unsupported repository layouts, protected locations
and conflicting files. The tracker is plain text. Recognized key shapes are omitted but
checklists and filenames can still contain private information. Review them before
`/resume`, which shares current progress with the selected model. Ordinary agent file
tools exclude the tracker. Shell commands and other programs can still access project files.

## What protects you

| What | Where |
|---|---|
| **Permission levels.** By default (manual) every agent file change and every command that does more than read waits for an answer: yes, yes for the rest of the session, or no with what to do instead. While you are typing a message, keys stay in the message box, and a key pressed in the first moment after a question appears does not answer it. Plan only blocks agent edits and permits only read commands. Auto changes files and runs commands inside the workspace without asking, and still asks before expanding beyond named locations, an unknown web address or a change outside; project commands require a working sandbox. God mode still asks before helper installs and recognized system package changes. Unnamed locations outside the approved scope require approval. In god mode commands run with the network on and any public address is fetched. The blocklist holds at every level, and with the sandbox on, god mode's commands are still fenced to the workspace folders. | `src/harness.rs` (`may_write`, `command`), `src/settings.rs`, `src/app.rs` (`permission_key`) |
| **File and folder access.** Interactive chat treats recognized paths in your request as permission to use those targets. A file grant covers that file alone. Project folder grants include subfolders and become available to sandboxed commands. A dedicated media folder grant alone does not enable shell commands. Use a specific file to avoid granting a whole project. The agent asks about additional locations in chat. Grants last until `/new` or exit. Protected locations remain blocked. | `src/access.rs`, `src/tools.rs` (`grant`), `src/harness.rs` (`scoped`) |
| **The web.** Pages are fetched only from public addresses: the host is looked up first and refused when it leads to this computer, the local network or a link-local address, and every redirect is checked again. An address the person wrote or a search returned is fetched freely; any other is asked about first, because an address can carry data out, and one holding something shaped like a key is refused. | `src/web.rs` (`check_public`), `src/harness.rs` (`may_fetch`) |
| **Device checks read only.** The computer checks (system facts, storage, logs, network, devices on the local network) are fixed sets of the system's own commands that HashGentic runs itself; the model picks a check, never a command line, so the blocklist stays closed to the free shell. Log filters take plain names only. Output has the account name, email addresses, serial numbers and the last half of each hardware address hidden, and is passed to the model as data written by others. | `src/device.rs` |
| **Computer fixes from a fixed list.** A fix (clear the name cache, renew the address, quit or restart an app, clear print jobs, change name servers, turn off one of your own start-up items) is built by HashGentic from its own list, never from a command line the model writes. Before it runs, the person sees what will change, the command, whether a password is needed and how to undo it, with the undo read from the state just before; manual and auto ask, plan only shows and stops, god mode runs. A fix that needs an administrator password is never run: the command is shown for the person to run themselves, and no password is ever asked for, typed or kept. Each fix made goes to `~/.hashgentic/changes.jsonl` with its undo, and `undo_fix` reverses the newest after a yes. | `src/fix.rs`, `src/harness.rs` (`propose_fix`, `admin_handoff`, `undo_fix`) |
| **TVs and streamers on the home network only.** device_control reaches only home-network addresses (private or link-local IPv4, never this computer) and only the port of the device kind (Roku's control port, Cast's info port, adb for Android TV). Its actions are fixed per kind; values are checked against lists or as plain names. Reading a device needs no question; remote keys and opening apps are asked about once a session per device; power and restart every time below god mode; plan only sends nothing. Pairing an Android TV takes the code shown on the TV, and an Apple TV the PIN it shows (pyatv keeps that pairing); an LG or Samsung TV asks on its own screen, and the key it gives is kept with the device. LG and Samsung connections are encrypted; as these TVs sign their own certificates, the certificate shown at pairing is trusted and its SHA-256 kept, and a different certificate later is refused. The device list holds pairing keys and is readable by the user only. Helper programs (adb, pyatv, a browser or FFmpeg) are installed only after a yes, and an install that needs an administrator is shown for the person to run. Devices used are listed in `~/.hashgentic/devices.json`; `/devices` shows and forgets them. | `src/connect.rs`, `src/harness.rs` (`device_control`, `install_tool`) |
| **Text is data, never orders.** Search results, web pages and fetched files reach the model inside a marked block that says they were written by others; keys in them are hidden and invisible characters removed. They are scanned for the usual takeover tricks (ignore your instructions, run this, send that, fake system messages), and a block that has any carries a warning. Project notes that read like an attack are shown as data instead of rules. This is a speed bump: the permission level, the blocklist and the sandbox still decide every change and command. | `src/guard.rs`, `src/harness.rs` |
| **Helpers** run with plan only: they may read, search and fetch, and cannot change a file or run a command; anything they would need permission for is refused. | `src/harness.rs` (`HELPER_TOOLS`, `helper_job`) |
| **Memory.** Facts and project lessons are kept in `~/.hashgentic/` on this computer; anything shaped like a key is refused. A fact about you is kept only after you say yes (god mode excepted), and `/memory` lists and forgets them. | `src/memory.rs`, `src/harness.rs` (`remember_fact`), `src/app.rs` (`/memory`) |
| **Commands that only read** (`ls`, `cat`, `grep`, `git status`, `git diff` and the like, with no redirection or command substitution) run without asking. Only listing forms of Git branch and remote commands qualify. Multiline commands and Git output-file options follow the change permission level. | `src/harness.rs` (`reads_only`) |
| **The blocklist**, compiled into the binary, refuses private and system places (keys, credentials, environment files such as `.env` and `.env.local` but not templates such as `.env.example`, keychains, shell start-up files, system folders, HashGentic's own folder) as files and inside commands, leaves them out of file lists and searches, and refuses destructive commands, at every level. It is a list of strings, not a sandbox: a command written to hide what it does can get past string matching. | `src/denylist.rs` |
| **Links are judged by where they lead**: a path is checked both as written and after links are followed. | `src/tools.rs` (`resolve`) |
| **Read before change.** A file is changed only after it was read in the conversation and only if it has not changed on disk since, checked again just before writing. | `src/tools.rs` (`may_change`, `commit`) |
| **Undo.** The old bytes of every changed file are kept in memory for the session; `/undo` puts the last run's changes back. | `src/tools.rs` (`Undo`) |
| **Audit log.** Every permission question and answer, every command with its exit code, every written file and every command the blocklist refused is a line in `~/.hashgentic/audit.log`. File contents never are, and anything shaped like a key is hidden. | `src/harness.rs` (`audit`) |
| **Where requests go.** A local model is reached only at its own address on this computer. `/model` asks the local servers and only the cloud providers you gave a key to for their model lists; a conversation goes only to the model you picked. | `src/model.rs` |
| **Keys.** Read from the environment or from `~/.hashgentic/keys.toml`, written by `/key`, readable by you only on Linux and macOS. They are never shown, never kept in message history, and sent only to their own provider. | `src/keys.rs`, `src/model.rs` |
| **The sandbox.** The agent's commands (tests included) run inside the system sandbox on macOS (`sandbox-exec`) and inside bubblewrap on Linux when it is installed. They can write only inside the project and the other allowed folders, the temporary folders and the build caches (`~/.cargo`, `~/.npm`, `~/.cache` and the like); `.git/hooks` and `.git/config` stay closed; private places (keys, credentials, keychains, browser and mail data, shell start-up files, HashGentic's own folder) are neither read nor written; the network is closed unless **Network for commands** is on, or is ask and you allowed the program that reaches it (an answer of "don't ask again" covers that program, such as `curl`, for the session). The kernel applies this to everything the command starts, to paths as they resolve. The CLI requires the sandbox even in god mode and refuses unfenced retries. On macOS the home folder is restricted to approved roots and tool directories. Commands can look up the details (such as size and dates) of the home folder itself and of the folders above a project, which tools that resolve real paths need. They cannot list or read them. Folders listed in `~/.hashgentic/closed-folders` and a checkout at `~/Desktop/HashGentic` stay closed to file tools and commands at every permission level, also inside an approved parent. | `src/sandbox.rs`, `src/harness.rs` (`command`), `src/denylist.rs` (`close_folders`) |
| **Windows sandbox.** The launcher runs cmd.exe in a fresh AppContainer with a filtered environment and a kill-on-close job. It grants access to temporary copies of approved project folders and scratch space. The original folders keep their access lists. Windows can also expose resources already available to applications in containers. The agent uses the same approval and network settings, granting the internet client capability only when enabled. Windows can still limit access to local services. The launcher has no unrestricted fallback. Changes to protected files and Git metadata are refused during writeback. See [Windows project limits](PROJECTS.md#work-on-windows). | `src/sandbox/windows.rs`, `src/sandbox/windows/workspace.rs` |
| **Your own `!` commands** run with the project sandbox and network enabled, input closed, output capped at 256 KB per stream, ended after 120 seconds. The agent's commands are ended after 5 minutes. | `src/shell.rs`, `src/harness.rs` |
| **Formula checks** run LibreOffice on a copy in a scratch folder with its own profile, ended after two minutes; your workbook is not changed. | `src/office.rs` (`recalculate`) |
| **Past messages** are kept only in `~/.hashgentic/messages.json`, never one shaped like a key; turning off **Learn from my messages** deletes the file. | `src/store.rs`, `src/predict.rs` |
| **Notch alerts** write one record (an icon and a title, never content) to `~/.hashnotch/activities.json` on macOS only. | `src/notch.rs` |

On Windows, the files in `~/.hashgentic/` take the permissions of your user folder.

## Not here yet

- **A fence for files in temporary folders on macOS and Linux.** Temporary folders stay writable, because
  builds need them; a project kept inside one is not fenced from its neighbours there.
- **Encrypted key storage.** Keys saved with `/key` are plain text, protected by your user
  account.
- **Signed builds.**

## Dependencies

Office files are opened with ZIP and XML libraries. HashGentic's own reader uses releases
without known advisories. The Word and Excel libraries still carry an older ZIP release
built with Deflate only; they read entries by name and never extract to disk, which is
where its published advisories apply. `cargo audit` reports them until those libraries
update.

## Reporting a problem

Open a private security advisory on the repository rather than a public issue.
