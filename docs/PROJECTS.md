# HashGentic project access and web search

## Search without sharing project context

Start `hashgentic` and enter `/web Rust release notes`. The search uses separate conversation history and exposes web search, public page fetching and questions to the model. Follow-up messages stay in that context. Use `/web` with a query to make the choice explicit, especially when a request could also mean searching code.

Your model provider receives the message you type. Leave private filenames and secrets out of the query. A web search requires an internet connection.

## Approve one project

1. Start `hashgentic -C .` from the project or enter `/project PATH` inside a chat.
2. Review the folder shown. Type `yes` to approve it for this chat. Typing `no` leaves files closed.
3. Use `/project` after a web search to return to the approved project. Use `/new` to clear the conversation and folder approval.

Choose a dedicated project directory. The home directory and the private development checkout at `~/Desktop/HashGentic` cannot be selected. A different folder requires its own approval. Project approval can expose project notes, filenames and requested content to the chosen model. Review [what is stored locally](SECURITY.md) before using a cloud provider.

## Where the plan goes

After approval, the terminal looks for `HashGentic tracker.md`. In a supported Git checkout it excludes the tracker through the private Git exclude file. A conflicting or tracked file can prevent tracking. The checklist is plain text. Review it with `/tracker` before choosing `/resume`.

Continue to [coding and recovery](CODING.md).

[HashGentic documentation](README.md) · [Command reference](GUIDE.md#commands) · [Security](SECURITY.md)
