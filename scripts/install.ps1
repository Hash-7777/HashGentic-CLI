# Installs the latest HashGentic for Windows into %LOCALAPPDATA%\HashGentic,
# after checking its checksum, and adds that folder to your PATH.
#
#   irm https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.ps1 | iex
$ErrorActionPreference = "Stop"
$repo = "Hash-7777/HashGentic-CLI"
$dir = Join-Path $env:LOCALAPPDATA "HashGentic"

# The latest full release: the release page's redirect names it, with no
# request limit; GitHub's API is the fallback.
$tag = $null
try {
  $r = Invoke-WebRequest "https://github.com/$repo/releases/latest" -UseBasicParsing -Method Head
  $uri = if ($r.BaseResponse.ResponseUri) { $r.BaseResponse.ResponseUri.AbsoluteUri } else { $r.BaseResponse.RequestMessage.RequestUri.AbsoluteUri }
  if ($uri -match '/releases/tag/([^/?#]+)') { $tag = $Matches[1] }
} catch {}
if (-not $tag) { $tag = (Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest").tag_name }
$name = "hashgentic-$tag-windows-x86_64"
$base = "https://github.com/$repo/releases/download/$tag"
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ([System.Guid]::NewGuid())
New-Item -ItemType Directory $tmp | Out-Null

Write-Host "Downloading HashGentic $tag for Windows"
Invoke-WebRequest "$base/$name.zip" -OutFile "$tmp\$name.zip"
Invoke-WebRequest "$base/$name.zip.sha256" -OutFile "$tmp\$name.zip.sha256"
$want = (Get-Content "$tmp\$name.zip.sha256").Split(" ")[0].Trim()
$have = (Get-FileHash "$tmp\$name.zip" -Algorithm SHA256).Hash.ToLower()
if ($want -ne $have) { Remove-Item -Recurse $tmp; throw "The checksum does not match. Nothing was installed." }

Expand-Archive "$tmp\$name.zip" -DestinationPath $tmp
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item "$tmp\$name\hashgentic.exe" $dir -Force
Remove-Item -Recurse $tmp

$path = [Environment]::GetEnvironmentVariable("Path", "User")
if (-not ($path -split ";" | Where-Object { $_ -eq $dir })) {
  [Environment]::SetEnvironmentVariable("Path", "$path;$dir", "User")
  Write-Host "Added $dir to your PATH. Open a new terminal, then type hashgentic."
} else {
  Write-Host "Installed. Type hashgentic in any project folder."
}
