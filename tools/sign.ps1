# Signs with RustySalamander's signing key (minisign), which asks for the
# key's password; each signature is <file>.minisig next to the file.
#
#   tools\sign.ps1 <file> [<file> ...]   release zips: the program's and the official plugins'
#                                        (wildcards work: tools\sign.ps1 target\sign\*.zip)
#   tools\sign.ps1 -Official             plugins\official.toml: raises its serial, sets its date
#                                        six months ahead, and signs it (commit both files)
#
# The key: %USERPROFILE%\.minisign\rustysalamander.key, or -Key <file>. It
# never goes into a repository. docs/DEVELOPMENT.md, Signing, says more.

# files by position only: a path is never taken for -Key
[CmdletBinding(PositionalBinding = $false)]
param(
    [switch]$Official,
    [string]$Key = "$env:USERPROFILE\.minisign\rustysalamander.key",
    [Parameter(Position = 0, ValueFromRemainingArguments = $true)][string[]]$Files
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
if (-not (Get-Command minisign -ErrorAction SilentlyContinue)) { throw "minisign is not installed: winget install jedisct1.minisign" }
if (-not (Test-Path $Key -PathType Leaf)) { throw "No signing key at $Key" }

if ($Official) {
    $list = Join-Path $root "plugins\official.toml"
    $text = [IO.File]::ReadAllText($list) -replace "`r`n", "`n"
    $serial = [int64]([regex]::Match($text, '(?m)^serial = (\d+)').Groups[1].Value) + 1
    $expires = (Get-Date).AddMonths(6).ToString("yyyy-MM-dd")
    $text = $text -replace '(?m)^serial = \d+', "serial = $serial" -replace '(?m)^expires = "[^"]*"', "expires = `"$expires`""
    # as stored in the repository (LF), which is what the program checks
    [IO.File]::WriteAllText($list, $text, (New-Object Text.UTF8Encoding $false))
    Write-Output "official.toml: serial $serial, valid until $expires"
    $Files = @($list)
}
if (-not $Files) { throw "Nothing to sign: give files, or -Official" }
$Files = @($Files | ForEach-Object { Resolve-Path $_ } | ForEach-Object { $_.Path })
foreach ($f in $Files) { if (-not (Test-Path $f -PathType Leaf)) { throw "Not a file: $f" } }

& minisign -S -s $Key -m @Files
if ($LASTEXITCODE -ne 0) { throw "minisign failed" }
# the public key checks each signature, as the program will
$pub = (Get-Content "$Key.pub" -ErrorAction SilentlyContinue | Select-Object -Last 1)
foreach ($f in $Files) {
    # minisign 2 names an SLH-DSA signature <file>.minisig2; the program reads <file>.minisig
    if (Test-Path "$f.minisig2") { Move-Item "$f.minisig2" "$f.minisig" -Force }
    if ($pub) {
        & minisign -V -P $pub -x "$f.minisig" -m $f -q
        if ($LASTEXITCODE -ne 0) { throw "The signature of $f doesn't check out" }
    }
    Write-Output "signed: $f.minisig"
}
