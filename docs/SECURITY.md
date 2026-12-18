# Security

HashGentic runs on your machine with your files, your shell and, if you choose, your
API keys. This page says what protects you and what does not exist yet. Every line points
at the code that makes it true.

## Project tracker

Interactive chat maintains `HashGentic tracker.md` automatically, including during plan
mode. This local bookkeeping is separate from agent edit permissions. In a standard Git
checkout the terminal checks for tracked files and adds a private ignore rule under
`.git/info/exclude` if needed. It skips unsupported repository layouts, protected locations
and conflicting files. The tracker is plain text. Recognized key shapes are omitted but
checklists and filenames can still contain private information. Review them before
`/resume`, which shares current progress with the selected model. Ordinary agent file
tools exclude the tracker. Shell commands and other programs can still access project files.

## What protects you

| What | Where |
|---|---|
| **Permission levels.** By default (manual) every agent file change and every command that does more than read waits for an answer: yes, yes for the rest of the session, or no with what to do instead. Plan only blocks agent edits and permits only read commands. Auto changes files and runs commands inside the workspace without asking, and still asks before a new folder, an unknown web address or a change outside; without a working sandbox it asks before every command that does more than read. God mode still asks before helper installs and recognized system package changes. Otherwise new folders join the workspace, commands run with the network on and any public address is fetched. The blocklist holds at every level, and with the sandbox on, god mode's commands are still fenced to the workspace folders. | `src/harness.rs` (`may_write`, `command`), `src/settings.rs` |
| **Other folders.** Paths outside the folder HashGentic started in are refused until the person allows the folder they are in, once ("Work in this folder?"). An allowed folder is part of the workspace for the session: read, written and fenced like the project. Private and system places can never be added. | `src/tools.rs` (`add_root`), `src/harness.rs` (`allow_folder`) |
| **The web.** Pages are fetched only from public addresses: the host is looked up first and refused when it leads to this computer, the local network or a link-local address, and every redirect is checked again. An address the person wrote or a search returned is fetched freely; any other is asked about first, because an address can carry data out, and one holding something shaped like a key is refused. | `src/web.rs` (`check_public`), `src/harness.rs` (`may_fetch`) |
| **Device checks read only.** The computer checks (system facts, storage, logs, network, devices on the local network) are fixed sets of the system's own commands that HashGentic runs itself; the model picks a check, never a command line, so the blocklist stays closed to the free shell. Log filters take plain names only. Output has the account name, email addresses, serial numbers and the last half of each hardware address hidden, and is passed to the model as data written by others. | `src/device.rs` |
| **Computer fixes from a fixed list.** A fix (clear the name cache, renew the address, quit or restart an app, clear print jobs, change name servers, turn off one of your own start-up items) is built by HashGentic from its own list, never from a command line the model writes. Before it runs, the person sees what will change, the command, whether a password is needed and how to undo it, with the undo read from the state just before; manual and auto ask, plan only shows and stops, god mode runs. A fix that needs an administrator password is never run: the command is shown for the person to run themselves, and no password is ever asked for, typed or kept. Each fix made goes to `~/.hashgentic/changes.jsonl` with its undo, and `undo_fix` reverses the newest after a yes. | `src/fix.rs`, `src/harness.rs` (`propose_fix`, `admin_handoff`, `undo_fix`) |
| **TVs and streamers on the home network only.** device_control reaches only home-network addresses (private or link-local IPv4, never this computer) and only the port of the device kind (Roku's control port, Cast's info port, adb for Android TV). Its actions are fixed per kind; values are checked against lists or as plain names. Reading a device needs no question; remote keys and opening apps are asked about once a session per device; power and restart every time below god mode; plan only sends nothing. Pairing an Android TV takes the code shown on the TV, and an Apple TV the PIN it shows (pyatv keeps that pairing); an LG or Samsung TV asks on its own screen, and the key it gives is kept with the device. LG and Samsung connections are encrypted; as these TVs sign their own certificates, the certificate shown at pairing is trusted and its SHA-256 kept, and a different certificate later is refused. The device list holds pairing keys and is readable by the user only. Helper programs (adb, pyatv, a browser or FFmpeg) are installed only after a yes, and an install that needs an administrator is shown for the person to run. Devices used are listed in `~/.hashgentic/devices.json`; `/devices` shows and forgets them. | `src/connect.rs`, `src/harness.rs` (`device_control`, `install_tool`) |
| **Text is data, never orders.** Search results, web pages and fetched files reach the model inside a marked block that says they were written by others; keys in them are hidden and invisible characters removed. They are scanned for the usual takeover tricks (ignore your instructions, run this, send that, fake system messages), and a block that has any carries a warning. Project notes that read like an attack are shown as data instead of rules. This is a speed bump: the permission level, the blocklist and the sandbox still decide every change and command. | `src/guard.rs`, `src/harness.rs` |
| **Helpers** run with plan only: they may read, search and fetch, and cannot change a file or run a command; anything they would need permission for is refused. | `src/harness.rs` (`HELPER_TOOLS`, `helper_job`) |
| **Memory.** Facts and project lessons are kept in `~/.hashgentic/` on this computer; anything shaped like a key is refused. A fact about you is kept only after you say yes (god mode excepted), and `/memory` lists and forgets them. | `src/memory.rs`, `src/harness.rs` (`remember_fact`), `src/app.rs` (`/memory`) |
| **Commands that only read** (`ls`, `cat`, `grep`, `git status`, `git diff` and the like, with no redirection or command substitution) run without asking. | `src/harness.rs` (`reads_only`) |
| **The blocklist**, compiled into the binary, refuses private and system places (keys, credentials, environment files such as `.env` and `.env.local` but not templates such as `.env.example`, keychains, shell start-up files, system folders, HashGentic's own folder) as files and inside commands, leaves them out of file lists and searches, and refuses destructive commands, at every level. It is a list of strings, not a sandbox: a command written to hide what it does can get past string matching. | `src/denylist.rs` |
| **Links are judged by where they lead**: a path is checked both as written and after links are followed. | `src/tools.rs` (`resolve`) |
| **Read before change.** A file is changed only after it was read in the conversation and only if it has not changed on disk since, checked again just before writing. | `src/tools.rs` (`may_change`, `commit`) |
| **Undo.** The old bytes of every changed file are kept in memory for the session; `/undo` puts the last run's changes back. | `src/tools.rs` (`Undo`) |
| **Audit log.** Every permission question and answer, every command with its exit code, every written file and every command the blocklist refused is a line in `~/.hashgentic/audit.log`. File contents never are, and anything shaped like a key is hidden. | `src/harness.rs` (`audit`) |
| **Where requests go.** A local model is reached only at its own address on this computer. `/model` asks the local servers and only the cloud providers you gave a key to for their model lists; a conversation goes only to the model you picked. | `src/model.rs` |
| **Keys.** Read from the environment or from `~/.hashgentic/keys.toml`, written by `/key`, readable by you only on Linux and macOS. They are never shown, never kept in message history, and sent only to their own provider. | `src/keys.rs`, `src/model.rs` |
| **The sandbox.** The agent's commands (tests included) run inside the system sandbox on macOS (`sandbox-exec`) and inside bubblewrap on Linux when it is installed. They can write only inside the project and the other allowed folders, the temporary folders and the build caches (`~/.cargo`, `~/.npm`, `~/.cache` and the like); `.git/hooks` and `.git/config` stay closed; private places (keys, credentials, keychains, browser and mail data, shell start-up files, HashGentic's own folder) are neither read nor written; the network is closed unless **Network for commands** is on, or is ask and you allowed the program that reaches it (an answer of "don't ask again" covers that program, such as `curl`, for the session). The kernel applies this to everything the command starts, to paths as they resolve. When the sandbox refuses part of a command, you are asked whether to run it again outside the sandbox (in manual and auto; "don't ask again" covers that program for the session); a yes runs that command once more without the fence, the blocklist still checked first, and the run is logged. A declined retry of the same command in the same folder stays declined for the run. An enabled sandbox that fails to prepare stops the command. God mode and plan only never run a command outside. Where there is no sandbox, every command that does more than read is asked first, in every level. | `src/sandbox.rs`, `src/harness.rs` (`command`) |
| **Your own `!` commands** run in the project folder with the system shell, input closed, output capped at 256 KB per stream, ended after 120 seconds. The agent's commands are ended after 5 minutes. | `src/shell.rs`, `src/harness.rs` |
| **Formula checks** run LibreOffice on a copy in a scratch folder with its own profile, ended after two minutes; your workbook is not changed. | `src/office.rs` (`recalculate`) |
| **Past messages** are kept only in `~/.hashgentic/messages.json`, never one shaped like a key; turning off **Learn from my messages** deletes the file. | `src/store.rs`, `src/predict.rs` |
| **Notch alerts** write one record (an icon and a title, never content) to `~/.hashnotch/activities.json` on macOS only. | `src/notch.rs` |

On Windows, the files in `~/.hashgentic/` take the permissions of your user folder.

## Not here yet

- **A sandbox on Windows.** There, every command the agent wants to run is asked first.
- **A fence for files in temporary folders.** Temporary folders stay writable, because
  builds need them; a project kept inside one is not fenced from its neighbours there.
- **Encrypted key storage.** Keys saved with `/key` are plain text, protected by your user
  account.
- **Signed builds.**

## Reporting a problem

Open a private security advisory on the repository rather than a public issue.
