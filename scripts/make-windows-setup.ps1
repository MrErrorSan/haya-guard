# Builds build\Haya-Guard-Setup-<version>.exe: the three programs, the list of licences, then the Inno Setup script.
# Needs Inno Setup 6.5+ (winget install JRSoftware.InnoSetup) and Rust, either in Windows with MSVC or, with -Wsl, in WSL
# with the x86_64-pc-windows-gnu target, mingw-w64 and cargo-about (cargo install cargo-about --locked --features cli).
param([switch]$Wsl, [string]$Distro = 'Ubuntu-24.04')

$ErrorActionPreference = 'Stop'
if ($env:HAYA_TEST_KEY -or $env:HAYA_TEST_FEED) { throw 'HAYA_TEST_KEY or HAYA_TEST_FEED is set. That makes a test build, which must never be installed or published.' }
$root = Split-Path $PSScriptRoot
if ((Get-Content -Raw "$root\app\Cargo.toml") -notmatch '(?m)^version\s*=\s*"([^"]+)"') { throw 'No version in app\Cargo.toml' }
$version = $Matches[1]
$iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 not found. Install it with: winget install JRSoftware.InnoSetup' }
$bin = "$root\build\bin"
New-Item -ItemType Directory -Force $bin | Out-Null

if ($Wsl) {
    $unix = '/mnt/' + $root.Substring(0, 1).ToLower() + $root.Substring(2).Replace('\', '/')
    $t = 'x86_64-pc-windows-gnu/release'
    $build = @"
set -e; . ~/.cargo/env
cd '$unix/engine'; CARGO_TARGET_DIR=~/haya-engine-target cargo build --release --locked --target x86_64-pc-windows-gnu --bins
cd '$unix/app'; CARGO_TARGET_DIR=~/haya-app-target cargo build --release --locked --target x86_64-pc-windows-gnu
cargo about generate --fail -c ../packaging/about.toml -o ../build/bin/NOTICES.txt ../packaging/about.hbs
cp ~/haya-engine-target/$t/haya-guard-service.exe ~/haya-app-target/$t/haya-guard.exe ~/haya-app-target/$t/haya-guard-watcher.exe '$unix/build/bin/'
# (PowerShell ends the script with a carriage return, which belongs in a comment)
#
"@.TrimEnd() -replace "`r", ''
    # Through standard input, so no quoting is lost on the way; progress goes to standard error, which isn't a failure
    $ErrorActionPreference = 'Continue'
    $build | wsl.exe -d $Distro -u root -- bash
    $ErrorActionPreference = 'Stop'
    if ($LASTEXITCODE) { throw 'The build failed' }
} else {
    # The C runtime goes inside, so the programs need nothing else on the PC
    $env:RUSTFLAGS = '-C target-feature=+crt-static'
    foreach ($crate in 'engine', 'app') {
        Push-Location "$root\$crate"
        try {
            cargo build --release --locked --bins
            if ($LASTEXITCODE) { throw "The build of $crate failed" }
            if ($crate -eq 'app') {
                cargo about generate --fail -c ..\packaging\about.toml -o "$bin\NOTICES.txt" ..\packaging\about.hbs
                if ($LASTEXITCODE) { throw 'cargo about failed' }
            }
            Copy-Item target\release\haya-guard*.exe $bin
        } finally { Pop-Location }
    }
}

& $iscc /Q "/DAppVersion=$version" "$root\packaging\windows\HayaGuard.iss"
if ($LASTEXITCODE) { throw 'Inno Setup failed' }
Get-Item "$bin\*.exe", "$root\build\Haya-Guard-Setup-$version.exe" | Select-Object Name, @{ n = 'MB'; e = { [math]::Round($_.Length / 1MB, 2) } }
