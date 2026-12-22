# HashGentic project access and web search

## Name the work

Start `hashgentic` and describe what you want to do. A chat can use files from several places. The first project folder becomes the base for relative paths and project checks.

| Your request | What it allows |
| --- | --- |
| Read `~/Documents/brief.txt` | The named file. Its parent and neighboring files stay outside the grant. |
| Review the "Shop" folder on my Desktop | The folder and its contents. Use straight quotes around names with spaces. |
| Compare `~/Shop/cart.rs` with `~/Archive/cart.rs` | Both named files in the same chat. |
| Run the tests in this project | The current project folder, subject to command permissions. |

Use full paths for a second location. For an exact selection, use `hashgentic -C PATH` or `/project PATH`. The agent may ask about a location it cannot match confidently. Review the path before allowing a broader search. Declining leaves the existing scope in place. Use `/new` to clear the conversation and grants.

A folder grant can expose project instructions and requested file contents to the selected model. Searches can examine files throughout the named folder. Choose the smallest useful folder. Disk roots, the home directory, a checkout at `~/Desktop/HashGentic` and the folders you [keep closed](GUIDE.md#keep-a-folder-closed) remain protected. The selected permission level controls edits and commands. See [security limits](SECURITY.md).

For motion graphics, name a dedicated scene folder and any audio file you want to use. Rendering into a separate folder keeps the current project in place. The render itself grants no command access and starts no tracker. When working in a project, keep the scene in a subfolder.

## Search without sharing project context

Use `/web QUERY` for a search with separate conversation history and no local tools. Recognized web requests use this mode too. A task that names a source file to change stays with the project, even when it holds a link. Name a local file or folder to return to work, or use `/project` to return to the current project. Your provider receives your query. Leave private details out.

## Work on Windows

Try `/project "D:\Film Studio"` or ask to read `~\Documents\brief.txt`. Drive paths also accept forward slashes. After a web search, naming a local path returns you to local tools.

Select a local project with `/project`, then try `!dir`. Agent commands, shell-based tests and your own `!` commands use cmd.exe in Windows AppContainer. Use relative paths such as `src` and quote names with spaces. `hashgentic --capabilities` checks profile creation and reports media support. Building from source on Windows requires Rust 1.90 or newer.

Each command gets a temporary copy of the approved project folders. HashGentic maps a free drive letter to the copy for the command and removes that mapping afterwards. Large projects need additional disk space and startup time. Regular file changes and deletions are applied after the command exits, even if it returns a nonzero code. Commands classified as reads by the agent discard changes. Keep Git metadata changes outside this shell. Private files and directory links are omitted. Hard links, unusual file names and conflicting edits can prevent setup or writeback. Updates are per file, so review the project after an interrupted update.

Programs requiring absolute paths to your original project, user-only toolchains, credentials, persistent caches or local services may not work. File, document and media tools retain their own permissions.

## Choose whether to save progress

Opening a folder leaves the tracker alone. When the agent offers to save a multi-step project plan, choose **Save progress** or **Keep in memory**. Saving opens or creates `HashGentic tracker.md` in the first project folder. A supported Git checkout may gain a private ignore rule. The file is plain text. Use `/tracker` to open or create it locally and `/resume` to share the current plan and recorded paths with the model.

Continue to [coding and recovery](CODING.md).

[HashGentic documentation](README.md) · [Command reference](GUIDE.md#commands) · [Security](SECURITY.md)
