# Makes the setups and signed updates for tests\restore-test.ps1 -Updates, with a key of their own that is thrown away and
# an address on this PC. Changes nothing outside build\test-updates; what it makes is only for a PC that may be thrown away.
# Run scripts\make-windows-setup.ps1 first: this takes the window, the watcher and the licences from build\bin.
# Needs minisign 2 (winget install jedisct1.minisign) besides what that script needs.
$ErrorActionPreference = 'Stop'
if (Get-Service HayaGuard -ErrorAction SilentlyContinue) { throw 'Haya Guard is installed here. Its test updates are only made on a PC that may be thrown away.' }
$root = Split-Path $PSScriptRoot
$out = "$root\build\test-updates"
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory -Force "$out\feed", "$out\offers" | Out-Null
$iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 not found' }
if ((Get-Content -Raw "$root\app\Cargo.toml") -notmatch '(?m)^version\s*=\s*"([^"]+)"') { throw 'No version in app\Cargo.toml' }
$first = $Matches[1]

foreach ($k in 'ours', 'other') {
    minisign -G -W -f -p "$out\$k.pub" -s "$out\$k.key" | Out-Null
    if ($LASTEXITCODE) { throw 'No test key' }
}
$env:HAYA_TEST_KEY = (Get-Content "$out\ours.pub")[-1]
$env:HAYA_TEST_FEED = 'http://127.0.0.1:8765'
# Apart from the real build, so that a test build can never end up in a setup that is published
$env:CARGO_TARGET_DIR = "$out\target"
$env:RUSTFLAGS = '-C target-feature=+crt-static'

# A setup with the service of this version; the other programs are the same in all of them
function Setup($version, $service) {
    $bin = "$out\bin-$version"
    New-Item -ItemType Directory -Force $bin | Out-Null
    Copy-Item "$root\build\bin\*" $bin
    Copy-Item $service "$bin\haya-guard-service.exe" -Force
    & $iscc /Q /DTestBuild "/DAppVersion=$version" "/DBin=$bin" "/O$out\feed" "$root\packaging\windows\HayaGuard.iss"
    if ($LASTEXITCODE) { throw 'Inno Setup failed' }
}
function Build($version) {
    $env:HAYA_TEST_VERSION = $version
    Push-Location "$root\engine"
    try { cargo build --release --locked --bins; if ($LASTEXITCODE) { throw "The build of $version failed" } } finally { Pop-Location }
    Setup $version "$out\target\release\haya-guard-service.exe"
}
# offers\<name>.json, which the test copies to feed\update.json
function Offer($name, $version, $key) {
    $setup = Get-Item "$out\feed\Haya-Guard-Setup-$version.exe"
    $file = [ordered]@{ platform = 'windows-x64'; name = $setup.Name; size = $setup.Length; sha256 = (Get-FileHash $setup -Algorithm SHA256).Hash.ToLower() }
    $text = [ordered]@{ format = 1; app = 'HayaGuard'; version = $version; files = @($file) } | ConvertTo-Json -Compress -Depth 4
    [IO.File]::WriteAllText("$out\signed.json", $text)
    minisign -S -W -s "$out\$key.key" -x "$out\signed.minisig" -m "$out\signed.json" | Out-Null
    if ($LASTEXITCODE) { throw 'Not signed' }
    $json = [ordered]@{ signed = $text; signature = [IO.File]::ReadAllText("$out\signed.minisig") } | ConvertTo-Json -Compress
    [IO.File]::WriteAllText("$out\offers\$name.json", $json)
}

Build $first
Build '0.0.1'
Build '90.0.3'
$env:HAYA_TEST_CRASH = '1'
Build '90.0.2'
Remove-Item Env:HAYA_TEST_CRASH
# A version that can't run at all
'class P { static int Main() { return 1; } }' | Set-Content "$out\broken.cs"
& (Get-Item "$env:WINDIR\Microsoft.NET\Framework64\v4*\csc.exe").FullName /nologo "/out:$out\broken.exe" "$out\broken.cs"
Setup '90.0.1' "$out\broken.exe"

Offer 'older' '0.0.1' 'ours'
Offer 'wrong-key' '90.0.3' 'other'
Offer 'broken' '90.0.1' 'ours'
Offer 'crashes' '90.0.2' 'ours'
Offer 'good' '90.0.3' 'ours'
# Everything is signed. With these, someone could sign more for a PC that has a test build
Remove-Item "$out\ours.key", "$out\other.key" -Force
Move-Item "$out\feed\Haya-Guard-Setup-$first.exe" "$out\first.exe"
Get-ChildItem "$out\first.exe", "$out\feed", "$out\offers" | Select-Object FullName, Length
