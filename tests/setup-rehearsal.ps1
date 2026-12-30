# Tries the real setup script with stand-in programs: install, update, updates that fail in each way and go back, a failed
# install, an uninstall during an update, one that is cancelled, one that can't put the PC back, and one that works. Windows'
# own tools (sc, taskkill) are only written down, never run, so the installed Haya Guard isn't touched. Needs no
# administrator rights and changes nothing but its own temporary folder and a "Haya Guard Rehearsal" entry, which is gone at the end.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$t = Join-Path $env:TEMP "haya-setup-$PID"
$bin = "$t\bin"; $app = "$t\app"; $calls = "$t\calls.txt"; $data = "$t\data"
New-Item -ItemType Directory -Force $bin, "${bin}2", $data | Out-Null
$iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1

# The stand-in writes down how it was called, with * when an update was marked as running, and ends with the exit code
# found in <first argument>.code. While <first argument>.new is there, it also writes new settings, as a new version may.
@"
using System; using System.IO;
class P { static int Main(string[] a) {
  string t = @"$t", me = Path.GetFileNameWithoutExtension(Environment.GetCommandLineArgs()[0]), c = a.Length > 0 ? a[0] : "open";
  if (c == "--repair-later") a[1] = File.Exists(a[1] + @"\unins000.exe") ? "app" : "elsewhere";
  string mark = me != "windows" && File.Exists(t + @"\data\updating") ? "*" : "";
  File.AppendAllText(t + @"\calls.txt", me.Replace("haya-guard-", "").Replace("haya-guard", "window") + " " + string.Join(" ", a) + mark + "\n");
  if (File.Exists(t + @"\" + c.Trim('-') + ".new")) File.WriteAllText(t + @"\data\config.json", "new");
  string f = t + @"\" + c.Trim('-') + ".code";
  return File.Exists(f) ? int.Parse(File.ReadAllText(f)) : 0; } }
"@ | Set-Content "$t\p.cs"
# Two versions whose programs differ, so that it shows which one is in place
foreach ($v in 1, 2) {
    $b = if ($v -eq 1) { $bin } else { "${bin}2" }
    & (Get-Item "$env:WINDIR\Microsoft.NET\Framework64\v4*\csc.exe").FullName /nologo "/out:$b\haya-guard.exe" "$t\p.cs"
    Copy-Item "$b\haya-guard.exe" "$b\haya-guard-service.exe"; Copy-Item "$b\haya-guard.exe" "$b\haya-guard-watcher.exe"
    foreach ($n in 'haya-guard', 'haya-guard-service', 'haya-guard-watcher') { [IO.File]::AppendAllText("$b\$n.exe", "$n version $v") }
    "notices $v" | Set-Content "$b\NOTICES.txt"
    & $iscc /Q /DRehearsal "/DAppVersion=0.0.$v" "/DBin=$b" "/O$t" "/Fsetup$v" "$root\packaging\windows\HayaGuard.iss"
    if ($LASTEXITCODE) { throw 'Inno Setup failed' }
}
Copy-Item "$bin\haya-guard.exe" "$t\windows.exe"
if ((Get-Item "$t\setup1.exe").VersionInfo.FileDescription -notlike 'TEST BUILD*') { throw 'A test setup must say so: scripts\release.ps1 looks for it' }

$failed = 0
function Check($what, $ok) { if ($ok) { "ok    $what" } else { $script:failed++; "FAIL  $what" } }
function Code($command, $n) { if ($n) { Set-Content "$t\$command.code" $n } else { Remove-Item "$t\$command.code" -ErrorAction SilentlyContinue } }
function Run($exe, $arguments, $want, $what) {
    Remove-Item $calls -ErrorAction SilentlyContinue
    $p = Start-Process $exe $arguments -PassThru
    if (-not $p.WaitForExit(60000)) { Stop-Process -Id $p.Id -Force; throw "$what did not end" }
    # The uninstaller goes on in a copy of itself after this one ends
    $end = (Get-Date).AddSeconds(15)
    do { Start-Sleep -Milliseconds 300; $got = if (Test-Path $calls) { (Get-Content $calls) -join ', ' } else { '' } } while ($got -ne $want -and (Get-Date) -lt $end)
    Start-Sleep -Milliseconds 700
    Check "$what`: $got" ($got -eq $want)
}
$quiet = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/DIR=`"$app`""
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\HayaGuardRehearsal_is1'
# Which version a program is. Never in the way of setup, which may be replacing it
function Version($file) {
    try { $f = [IO.File]::Open($file, 'Open', 'Read', 'ReadWrite, Delete') } catch { return '-' }
    try { [void]$f.Seek(-1, 'End'); [string][char]$f.ReadByte() } finally { $f.Dispose() }
}
# The version of each program, then what Windows lists and the settings
function InPlace {
    $programs = foreach ($n in 'haya-guard', 'haya-guard-watcher', 'haya-guard-service') { Version "$app\$n.exe" }
    "$(-join $programs) $((Get-ItemProperty $key).DisplayVersion) $(Get-Content "$data\config.json")"
}
function NothingKept { -not (Test-Path "$app\previous*") -and -not (Get-ChildItem $app -Recurse -Filter *.failed) -and -not (Test-Path "$data\config.previous.json") -and -not (Test-Path "$data\updating") }
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Haya Guard Rehearsal.lnk"
try {
    'old' | Set-Content "$data\config.json"
    Run "$t\setup1.exe" $quiet 'service --install' 'first install'
    Check 'files, entry and shortcut are there' ((Test-Path "$app\page\blocked.html") -and (Test-Path $key) -and (Test-Path $link))

    $close = 'windows taskkill.exe /F /IM haya-guard.exe'
    $stop = "$close, service --stop-for-update*, service --repair-later app*, $close"
    $kill = "windows taskkill.exe /F /IM haya-guard-service.exe, windows taskkill.exe /F /IM haya-guard-watcher.exe, $close"
    $back = "windows sc.exe failure HayaGuard reset= 0 actions= , $kill, service --ensure --by-setup*"

    # The new version was started, and wrote settings that the old one may not understand
    Code 'install' 1; 'x' | Set-Content "$t\install.new"
    Run "$t\setup2.exe" $quiet "$stop, service --install*, $back" 'update that does not run goes back'
    Check "the old programs, entry and settings are back: $(InPlace)" ((InPlace) -eq '111 0.0.1 old')
    Check 'nothing is left behind' (NothingKept)

    # The old one doesn't start at once either: setup tries again, and says that no update runs any more
    Code 'ensure' 1
    Run "$t\setup2.exe" $quiet "$stop, service --install*, $back, service --ensure --by-setup" 'going back tries twice to start the service'
    Code 'ensure' 0; Code 'install' 0; Remove-Item "$t\install.new"

    # A file that can't be replaced, after the window and the watcher were
    $held = [IO.File]::Open("$app\NOTICES.txt", 'Open', 'Read', 'None')
    Run "$t\setup2.exe" $quiet "$stop, $back" 'update that fails halfway goes back'
    $held.Dispose()
    Check "the old programs, entry and settings are back: $(InPlace)" ((InPlace) -eq '111 0.0.1 old')
    Check 'nothing is left behind' (NothingKept)

    # The service's own file is in use, so it is never replaced, although the others were. It counts as back
    $held = [IO.File]::Open("$app\haya-guard-service.exe", 'Open', 'Read', 'Read')
    Run "$t\setup2.exe" $quiet "$stop, $back" 'update that cannot replace the service goes back'
    $held.Dispose()
    Check "no new window or watcher stays with the old service: $(InPlace)" ((InPlace) -eq '111 0.0.1 old')
    Check 'nothing is left behind' (NothingKept)

    # The old files can't be kept, here because their folder can't be made: nothing is replaced
    $held = [IO.File]::Open("$app\previous.part", 'Create', 'Write', 'None')
    Run "$t\setup2.exe" $quiet "$close, service --stop-for-update*, service --repair-later app*, service --ensure --by-setup*" 'update that cannot keep the old files starts the service again'
    $held.Dispose(); Remove-Item "$app\previous.part"
    Check "nothing was replaced: $(InPlace)" ((InPlace) -eq '111 0.0.1 old')
    Check 'nothing is left behind' (NothingKept)

    # A program that stays in use can't be put back. The kept one is then the only good copy
    Code 'install' 1
    $setup = Start-Process "$t\setup2.exe" $quiet -PassThru
    while (-not (Test-Path "$app\previous\haya-guard-service.exe") -or (Version "$app\haya-guard-watcher.exe") -ne '2') { if ($setup.HasExited) { break }; Start-Sleep -Milliseconds 5 }
    $held = [IO.File]::Open("$app\haya-guard-watcher.exe", 'Open', 'Read', 'Read')
    if (-not $setup.WaitForExit(90000)) { Stop-Process -Id $setup.Id -Force; throw 'setup did not end' }
    $held.Dispose()
    Check 'one program that cannot be put back: all of the old ones are still kept' (-not ('', '-watcher', '-service' | Where-Object { (Version "$app\previous\haya-guard$_.exe") -ne '1' }))
    Check "the new ones and their entry are in place together: $(InPlace)" ((InPlace) -eq '222 0.0.2 old')
    Check 'the service is started all the same' ((Get-Content $calls)[-1] -eq 'service --ensure --by-setup*')
    Code 'install' 0

    # A second setup ends before it does anything
    'x' | Set-Content "$data\updating"
    $mutex = New-Object Threading.Mutex $true, 'HayaGuardRehearsal.Setup'
    Run "$t\setup2.exe" $quiet '' 'second setup at the same time does nothing'
    Check 'it leaves the mark and the kept files of the first' ((Test-Path "$data\updating") -and (Test-Path "$app\previous\haya-guard-watcher.exe"))
    $mutex.Dispose(); Remove-Item "$data\updating"

    Code 'stop-for-update' 1
    Run "$t\setup2.exe" $quiet "$close, service --stop-for-update*, service --ensure --by-setup*" 'update that cannot stop the service starts it again'
    Code 'stop-for-update' 0
    Run "$t\setup2.exe" $quiet "$stop, service --install*" 'update'
    Check "the new version is in place: $(InPlace)" ((InPlace) -eq '222 0.0.2 old')
    Check 'nothing is left behind' (NothingKept)

    'x' | Set-Content "$t\rolled-back"; Code 'install' 1
    Run "$t\setup2.exe" $quiet "$close, service --stop-for-update*, $close, service --install*" 'retry that is rolled back stays rolled back'
    Remove-Item "$t\rolled-back"; Code 'install' 0
    $un = "$app\unins000.exe"
    Code 'ensure' 3
    Run $un $quiet[0..1] 'service --ensure' 'uninstall during an update is refused'
    Check 'everything is still there' ((Test-Path "$app\haya-guard.exe") -and (Test-Path $key))
    Code 'ensure' 0; Code 'uninstall' 1
    Run $un $quiet[0..1] 'service --ensure, window --uninstall' 'uninstall that was cancelled'
    Check 'everything is still there' ((Test-Path "$app\haya-guard.exe") -and (Test-Path $key))
    Code 'uninstall' 0; Code 'remove' 1
    # Closes the message at the end. An uninstall started by hand waits for someone to read it.
    function Close-Message($what) {
        foreach ($i in 1..60) {
            $box = Get-Process _unins.tmp, _unins -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$env:TEMP*" -and $_.MainWindowTitle -match '^(Uninstall|Haya Guard Rehearsal Uninstall)$' } | Select-Object -First 1
            if ($box) { Start-Sleep -Milliseconds 300; [void]$box.CloseMainWindow(); if ($box.WaitForExit(5000)) { Check $what $true; return } }
            Start-Sleep -Milliseconds 250
        }
        Check $what $false
    }
    Run $un '/NORESTART' 'service --ensure, window --uninstall, service --remove' 'uninstall that cannot put the PC back'
    Close-Message 'it says so'
    Start-Sleep 1
    Check 'the app stays installed' ((Test-Path "$app\haya-guard-service.exe") -and (Test-Path $key))
    Code 'remove' 0
    'made later' | Set-Content "$app\page\data.js"
    Run $un '/NORESTART' 'service --ensure, window --uninstall, service --remove' 'uninstall'
    Close-Message 'it says that it is removed'
    foreach ($i in 1..20) { if (-not (Test-Path $app)) { break }; Start-Sleep -Milliseconds 250 }
    Check 'no file, entry or shortcut is left' (-not (Test-Path $app) -and -not (Test-Path $key) -and -not (Test-Path $link))
    Code 'install' 1
    Run "$t\setup1.exe" $quiet 'service --install' 'first install that fails'
    'x' | Set-Content "$t\rolled-back"
    Run "$app\unins000.exe" $quiet[0..1] '' 'removing what it left asks and starts nothing'
    foreach ($i in 1..20) { if (-not (Test-Path $app)) { break }; Start-Sleep -Milliseconds 250 }
    Check 'nothing is left of it' (-not (Test-Path $app) -and -not (Test-Path $key))
} finally {
    if (Test-Path "$app\unins000.exe") { 'uninstall', 'remove' | ForEach-Object { Code $_ 0 }; Start-Process "$app\unins000.exe" $quiet[0..1] -Wait; Start-Sleep 2 }
    Remove-Item $t -Recurse -Force -ErrorAction SilentlyContinue
}
"$failed failed"
exit [int]($failed -gt 0)
