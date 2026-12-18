# Installs the latest HashGentic for Windows into %LOCALAPPDATA%\HashGentic,
# after checking its checksum, and adds that folder to your PATH.
#
#   irm https://raw.githubusercontent.com/Hash-7777/HashGentic-CLI/main/scripts/install.ps1 | iex
& {
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
$repo = "Hash-7777/HashGentic-CLI"
$dir = Join-Path $env:LOCALAPPDATA "HashGentic"

# The latest full release: the release page's redirect names it, with no
# request limit; GitHub's API is the fallback.
$tag = $null
$meta = $null
try {
  $r = Invoke-WebRequest "https://github.com/$repo/releases/latest" -UseBasicParsing -Method Head
  $uri = if ($r.BaseResponse.ResponseUri) { $r.BaseResponse.ResponseUri.AbsoluteUri } else { $r.BaseResponse.RequestMessage.RequestUri.AbsoluteUri }
  if ($uri -match '/releases/tag/([^/?#]+)') { $tag = $Matches[1] }
} catch {}
if (-not $tag) {
  $meta = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest"
  $tag = $meta.tag_name
}
if (-not $tag) { throw "No release found." }
$installed = Join-Path $dir "hashgentic.exe"
$resolved = Get-Command hashgentic.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
if ($resolved.Source -eq $installed -and $tag -match '^v[0-9]+\.[0-9]+\.[0-9]+$') {
  $current = & $installed --version
  if ($current -match '^hashgentic ([0-9]+\.[0-9]+\.[0-9]+)$' -and [version]$Matches[1] -ge [version]$tag.Substring(1)) {
    Write-Host "$current is installed (published $tag). Skipping download."
    return
  }
}
$name = "hashgentic-$tag-windows"
$base = "https://github.com/$repo/releases/download/$tag"
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ([System.Guid]::NewGuid())
New-Item -ItemType Directory $tmp | Out-Null

try {
  Write-Host "Downloading HashGentic $tag for Windows"
  $archive = "$name.zip"
  $oldRelease = $false
  try {
    Invoke-WebRequest "$base/$archive" -UseBasicParsing -OutFile (Join-Path $tmp $archive)
  } catch {
    if ([int]$_.Exception.Response.StatusCode -ne 404) { throw }
    $oldRelease = $true
  }
  if ($oldRelease) {
    $name = "$name-x86_64"
    $archive = "$name.zip"
    Invoke-WebRequest "$base/$archive" -UseBasicParsing -OutFile (Join-Path $tmp $archive)
    $checksum = Join-Path $tmp "$archive.sha256"
    Invoke-WebRequest "$base/$archive.sha256" -UseBasicParsing -OutFile $checksum
    $want = (Get-Content $checksum -TotalCount 1).Split(" ")[0].Trim()
  } else {
    if (-not $meta) {
      $meta = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/tags/$tag"
    }
    $asset = $meta.assets | Where-Object { $_.name -eq $archive } | Select-Object -First 1
    if ($asset.digest -match '^sha256:([0-9a-f]{64})$') {
      $want = $Matches[1]
    } else {
      throw "GitHub did not publish a SHA-256 digest for the archive. Nothing was installed."
    }
  }
  $payload = Join-Path $tmp $archive
  $have = (Get-FileHash $payload -Algorithm SHA256).Hash
  if ($want -ne $have) { throw "The checksum does not match. Nothing was installed." }

  Expand-Archive $payload -DestinationPath $tmp
  New-Item -ItemType Directory -Force $dir | Out-Null
  Copy-Item (Join-Path (Join-Path $tmp $name) "hashgentic.exe") $dir -Force
} finally {
  Remove-Item -Recurse -Force $tmp
}

$path = [Environment]::GetEnvironmentVariable("Path", "User")
if (-not ($path -split ";" | Where-Object { $_ -eq $dir })) {
  [Environment]::SetEnvironmentVariable("Path", "$path;$dir", "User")
}
if (-not ($env:Path -split ";" | Where-Object { $_ -eq $dir })) {
  $env:Path = "$dir;$env:Path"
}
Write-Host "Installed. Type hashgentic to start."
}
