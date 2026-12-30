# Tries a draft release of Haya Guard on THIS PC, after asking, before it is published: installs its setup the way the updater does.
#   scripts\release.ps1 0.1.5
# Optional. GitHub builds, signs and publishes (.github/workflows/windows.yml). Needs gh, signed in.
param(
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$repo = 'MrErrorSan/haya-guard'
$tag = "v$Version"
$name = "Haya-Guard-Setup-$Version.exe"
$work = "$root\build\release-$Version"
$setup = "$work\$name"
$keys = @(Get-Content "$root\engine\update-keys.txt" | ForEach-Object Trim | Where-Object { $_ -and -not $_.StartsWith('#') })
if (-not $keys) { throw 'No keys in engine\update-keys.txt: installed copies would accept nothing.' }

$release = gh release view $tag --repo $repo --json isDraft | ConvertFrom-Json
if ($LASTEXITCODE) { throw "No release $tag. Push the tag first." }
if (-not $release.isDraft) { throw "$tag is already published. Use a new version number." }
New-Item -ItemType Directory -Force $work | Out-Null
gh release download $tag --repo $repo --pattern $name --dir $work --clobber
if ($LASTEXITCODE) { throw "Couldn't download $name" }

# Before anything runs: a test build trusts other keys, and could never update again
if ((Get-Item $setup).VersionInfo.FileDescription -like '*TEST BUILD*') { throw 'This is a test setup. It must not be installed or published.' }

$dir = "$env:ProgramFiles\Haya Guard"
$now = if (Test-Path "$dir\haya-guard.exe") { (Get-Item "$dir\haya-guard.exe").VersionInfo.ProductVersion } else { 'not installed' }
"This installs Haya Guard $Version on this PC, for real. It is now: $now."
'Windows asks for an administrator. The page check pauses for about a minute; the filter and the other settings stay on.'
'If the new version does not run, the one you have comes back.'
if ((Read-Host "Type $Version to go on, or anything else to stop") -ne $Version) { 'Stopped. Nothing was changed.'; return }
$run = Start-Process $setup '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /ALLUSERS /UPDATE=1' -PassThru
$null = $run.Handle
$run.WaitForExit()
if ($run.ExitCode) { throw "The setup failed with $($run.ExitCode)" }
$installed = (Get-Item "$dir\haya-guard.exe").VersionInfo.ProductVersion
if ($installed -notlike "$Version*") { throw "Haya Guard is $installed after the setup: $Version didn't run and the old version was put back." }
# The same, from the program itself
$text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes("$dir\haya-guard-service.exe"))
foreach ($k in $keys) { if (-not $text.Contains($k)) { throw 'This build does not have the keys from update-keys.txt.' } }
if ($text.Contains('http://127.0.0.1')) { throw 'This is a test build.' }
"Haya Guard $Version is installed. Test it. To publish it, approve the waiting run: https://github.com/$repo/actions"
