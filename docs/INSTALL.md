# Install HashGentic CLI

Copy the command for your terminal. It fetches the current release, checks the archive digest and installs one executable. The release includes all four narrators.

**macOS and Linux**

```sh
curl -fsSL https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.sh | HASHGENTIC_INSTALL_DIR="$HOME/.cargo/bin" sh && export PATH="$HOME/.cargo/bin:$PATH"
```

**Windows PowerShell**

```powershell
irm https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.ps1 | iex
```

Then type `hashgentic` in the same terminal.

## Choose a model

Open `/model` and select a configured local model or a cloud provider. For a cloud model, use the key entry screen. Check `/status` for the active model. Chat and coding need a model. Offline speech works independently.

## Check the installation

```sh
hashgentic --version
hashgentic --help
hashgentic --capabilities
```

If the version looks old, check `type -a hashgentic` in your shell or `Get-Command hashgentic -All` in PowerShell. Multiple copies can point to different releases. Close older sessions before starting the new version.

If verification fails, leave the existing installation in place and retry once the [release](https://github.com/Hash-7777/HashGentic-CLI/releases/latest) is available. Keep digest checks enabled. See [manual installation and signing status](release-notes/v1.6.5.md).

Next, [choose a project or search the web](PROJECTS.md).

[HashGentic documentation](README.md) · [Command reference](GUIDE.md#commands) · [Security](SECURITY.md)
