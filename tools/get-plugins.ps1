# Installs the official plugins (plugins\official.toml) from their newest
# releases for this program's plugin interface: each from its own
# repository, as the program's Settings -> Plugins does.
#
#   tools\get-plugins.ps1                  target\debug\plugins and target\release\plugins
#                                          (to run the program and the tests with the real plugins)
#   tools\get-plugins.ps1 -Dest <folder>   <folder>\plugins (tools\stage.ps1: the release package)
#
# A plugin's folder is updated in place: what a plugin saved there
# (known_hosts, its settings) stays. Each download is checked against the
# SHA-256 GitHub publishes for it. GITHUB_TOKEN, when set, is sent to
# GitHub's API (more requests an hour than without).
param([string[]]$Dest)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
if (-not $Dest) { $Dest = @("$root\target\debug", "$root\target\release") }

$api = (Select-String -Path "$root\crates\sal-plugin-api\src\abi.rs" -Pattern 'pub const VERSION: u32 = (\d+)').Matches[0].Groups[1].Value
$headers = @{ "User-Agent" = "RustySalamander-build"; "Accept" = "application/vnd.github+json" }
if ($env:GITHUB_TOKEN) { $headers.Authorization = "Bearer $env:GITHUB_TOKEN" }
$work = Join-Path $root "target\tmp\get-plugins"
if (Test-Path $work) { Remove-Item -Recurse -Force $work }
New-Item -ItemType Directory -Force $work | Out-Null

$list = Get-Content "$root\plugins\official.toml" -Raw
foreach ($block in ($list -split '(?m)^\[\[plugin\]\]' | Select-Object -Skip 1)) {
    $field = { param($name) [regex]::Match($block, "(?m)^$name = `"([^`"]*)`"").Groups[1].Value }
    # offered in Settings -> Plugins only, not packed with the program
    if ($block -match '(?m)^bundle = false') { continue }
    $id = & $field "id"
    $tag = & $field "tag"; if (-not $tag) { $tag = "$id-v" }
    $repo = & $field "repo"; if (-not $repo) { $repo = "nocturneop15/RustySalamander" }
    # the newest release that has a zip for this interface
    $found = $null
    # through a variable: PowerShell 7 passes the JSON array on as one item
    $releases = Invoke-RestMethod "https://api.github.com/repos/$repo/releases?per_page=50" -Headers $headers
    foreach ($r in $releases) {
        if ($r.draft -or -not $r.tag_name.StartsWith($tag)) { continue }
        $version = $r.tag_name.Substring($tag.Length)
        $asset = $r.assets | Where-Object { $_.name -eq "$id-$version-api$api.zip" } | Select-Object -First 1
        if ($asset) { $found = @{ version = $version; asset = $asset }; break }
    }
    if (-not $found) { throw "${id}: no release in $repo with a zip for plugin interface $api" }
    $zip = Join-Path $work $found.asset.name
    Invoke-WebRequest $found.asset.browser_download_url -OutFile $zip -Headers @{ "User-Agent" = "RustySalamander-build" }
    if ($found.asset.digest -match '^sha256:(.+)$') {
        $hash = (Get-FileHash $zip -Algorithm SHA256).Hash
        if ($hash -ne $Matches[1]) { throw "${id}: the download doesn't match its SHA-256 ($hash)" }
    }
    $unpacked = Join-Path $work $id
    Expand-Archive $zip -DestinationPath $unpacked
    if (-not (Test-Path "$unpacked\$id")) { throw "${id}: the zip has no folder $id" }
    foreach ($d in $Dest) {
        $target = Join-Path $d "plugins\$id"
        New-Item -ItemType Directory -Force $target | Out-Null
        Copy-Item "$unpacked\$id\*" $target -Recurse -Force
    }
    Write-Output ("{0,-8} {1,-14} {2}" -f $id, $found.version, $repo)
}
Remove-Item -Recurse -Force $work
