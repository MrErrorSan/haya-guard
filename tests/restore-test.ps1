# The real thing on a PC that may be thrown away: installs the built setup, checks that protection works, removes it after
# the real five-minute wait, and compares the PC before and after. Needs administrator rights.
#   powershell -ExecutionPolicy Bypass -File tests\restore-test.ps1 -Setup build\Haya-Guard-Setup-0.1.3.exe -ThrowawayPC
# With -Updates build\test-updates (made by tests\make-test-updates.ps1) it also tries real updates: refused ones, one that
# doesn't run, a good one, and a setup that is killed. -Setup is then build\test-updates\first.exe. Needs python.
param([Parameter(Mandatory)][string]$Setup, [string]$Updates, [switch]$ThrowawayPC)
$ErrorActionPreference = 'Stop'
if (-not $ThrowawayPC) { throw 'This changes DNS, browser and firewall settings. Run it in a virtual machine or on a build server, and say so with -ThrowawayPC.' }
# The service too: 32-bit PowerShell looks in another Program Files
if (Get-Service HayaGuard -ErrorAction SilentlyContinue) { throw 'Haya Guard is installed here. This test is only for a PC without it.' }
if (Test-Path "$env:ProgramFiles\HayaGuard", "$env:ProgramFiles\Haya Guard" | Where-Object { $_ }) { throw 'Haya Guard is installed here. This test is only for a PC without it.' }

$failed = 0
function Check($what, $ok) { if ($ok) { "ok    $what" } else { $script:failed++; "FAIL  $what" } }

# Runs a program and drops what it says on standard error. With 'Stop', Windows PowerShell takes that for an exception.
# A program that can't be started is still one. $LASTEXITCODE is the program's.
function Native([scriptblock]$run) { $ErrorActionPreference = 'Continue'; & $run 2>$null }

# Every place the app may write to
function Snapshot {
    $keys = 'HKLM\SOFTWARE\Policies', 'HKLM\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters', 'HKLM\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters', 'HKLM\SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters'
    foreach ($k in $keys) {
        # Lease times change by themselves. An empty NameServer is how Windows writes that DNS comes from the router: the same as none
        Native { reg.exe query $k /s } | Where-Object { $_.Trim() -and $_ -notmatch 'Lease|^\s+T[12]\s|Dhcpv6|DhcpInterfaceOptions|DhcpGatewayHardware|End of search|^\s+NameServer\s+REG_SZ\s*$' }
    }
    Get-DnsClientServerAddress | Sort-Object InterfaceAlias, AddressFamily | ForEach-Object { "dns $($_.InterfaceAlias) $($_.AddressFamily) $($_.ServerAddresses -join ',')" }
    Get-NetFirewallRule | Sort-Object Name | ForEach-Object { "firewall $($_.Name) $($_.Enabled) $($_.Action)" }
    Get-NetFirewallProfile | ForEach-Object { "profile $($_.Name) $($_.Enabled) $($_.DefaultOutboundAction)" }
    Get-ScheduledTask | Where-Object TaskPath -eq '\' | Sort-Object TaskName | ForEach-Object { "task $($_.TaskName)" }
    Get-Service | Where-Object Name -like '*Haya*' | ForEach-Object { "service $($_.Name)" }
    foreach ($p in "$env:ProgramFiles\Haya Guard", "$env:ProgramData\HayaGuard", "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Haya Guard.lnk") { "path $p $(Test-Path $p)" }
    Get-ChildItem HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall | ForEach-Object { "entry $($_.PSChildName)" }
}
function Compare-With($before, $what) {
    $diff = Compare-Object $before @(Snapshot)
    Check "$what`: the PC is exactly as it was" (-not $diff)
    $diff | Select-Object -First 40 | ForEach-Object { "      $($_.SideIndicator) $($_.InputObject)" }
}
function Online { try { (Invoke-WebRequest https://example.com/ -UseBasicParsing -TimeoutSec 20).StatusCode -eq 200 } catch { $false } }
function Address($name, $server) { $a = @{ Name = $name; Type = 'A'; DnsOnly = $true; ErrorAction = 'SilentlyContinue' }; if ($server) { $a.Server = $server }; (Resolve-DnsName @a | Where-Object IPAddress | Select-Object -First 1).IPAddress }
$exe = "$env:ProgramFiles\Haya Guard\haya-guard-service.exe"

function Install {
    $p = Start-Process $Setup '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -PassThru -Wait
    Check "setup ends well (exit code $($p.ExitCode))" ($p.ExitCode -eq 0)
    Start-Sleep 5
    $status = & $exe --status
    "      $status"
    foreach ($g in ($status | ConvertFrom-Json).status.guards) { if ($g.guard -ne 'watcher') { Check "guard on: $($g.guard)" $g.on } }
}
# Asks, waits and confirms on one connection, as the window does, then runs the uninstaller's own steps
function Remove-App {
    $pipe = New-Object IO.Pipes.NamedPipeClientStream '.', 'HayaGuard', 'InOut'; $pipe.Connect(5000)
    $w = New-Object IO.StreamWriter $pipe; $w.AutoFlush = $true; $r = New-Object IO.StreamReader $pipe
    $w.WriteLine('{"ask":{"what":"uninstall","code":null}}'); $wait = $r.ReadLine(); "      $wait"
    $w.WriteLine('"confirm"'); Check 'confirming before the wait is over is refused' ($r.ReadLine() -like '*refused*')
    Native { & $exe --remove }; Check 'removing without approval is refused' ($LASTEXITCODE -ne 0)
    $w.WriteLine('{"ask":{"what":"uninstall","code":null}}'); [void]$r.ReadLine()
    Start-Sleep 303
    $w.WriteLine('"confirm"'); Check 'confirming after the wait works' ($r.ReadLine() -eq '"ok"')
    $pipe.Dispose()
    & $exe --remove; Check 'everything is put back' ($LASTEXITCODE -eq 0)
}
# One request, as the window sends it
function Tell($request) {
    $pipe = New-Object IO.Pipes.NamedPipeClientStream '.', 'HayaGuard', 'InOut'
    try {
        $pipe.Connect(5000)
        $w = New-Object IO.StreamWriter $pipe; $w.AutoFlush = $true; $r = New-Object IO.StreamReader $pipe
        $w.WriteLine($request); $r.ReadLine() | ConvertFrom-Json
    } catch { $null } finally { $pipe.Dispose() }
}
function Until($seconds, $done) {
    $end = (Get-Date).AddSeconds($seconds)
    do { if (& $done) { return $true }; Start-Sleep -Milliseconds 500 } while ((Get-Date) -lt $end)
    $false
}
function Updating { (Tell '"updates"').updates }
# Puts another update.json online and presses Check now. Once in 10 seconds, or the service ignores it
function Offer($name) {
    Copy-Item "$Updates\offers\$name.json" "$Updates\feed\update.json" -Force
    Start-Sleep 11
    [void](Tell '"check_for_update"')
    Start-Sleep 1
    [void](Until 60 { $u = Updating; $u -and $u.state -ne 'checking' })
    $u = Updating
    "      $name`: $($u.state) $($u.other)"
}
function Protected-As-Before($what, $version) {
    Check "$what`: version $version answers" ((Tell '"version"').version -eq $version)
    foreach ($g in (Tell '"status"').status.guards) { if ($g.guard -ne 'watcher') { Check "$what`: guard on: $($g.guard)" $g.on } }
    Check "$what`: the person's own settings are kept" ((Tell '"settings"').settings.blocked_count -eq 1)
    Check "$what`: nothing says that an update runs" (-not (Test-Path "$data\updating"))
    $actions = (sc.exe qfailure HayaGuard) -join ' '
    Check "$what`: Windows restarts the service if it crashes" ($actions -match 'RESTART')
    Check "$what`: Windows lists version $version" ((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{5B0B8E0C-6A57-4E57-9C53-0B5B4E3A7D21}_is1').DisplayVersion -eq $version)
}
function Try-Updates {
    $script:data = "$env:ProgramData\HayaGuard"
    $first = (Tell '"version"').version
    $web = Start-Process python '-m', 'http.server', '8765', '--bind', '127.0.0.1', '--directory', "`"$Updates\feed`"" -PassThru -WindowStyle Hidden
    try {
        [void](Tell '{"block":"game.example"}')
        Check 'this copy can update itself' (Updating).available

        Offer 'older'
        Check 'an older version is not offered' ((Updating).state -eq 'latest')
        Offer 'wrong-key'
        Check 'a wrong key is not believed' ((Updating).state -eq 'no_answer' -and -not (Test-Path "$data\update\*.exe"))

        # One that can't run at all and one that crashes just after it started, each installed at the next start
        foreach ($bad in ('broken', '90.0.1'), ('crashes', '90.0.2')) {
            $name, $version = $bad
            Offer $name
            Check "$name`: the update is ready" ((Updating).state -eq 'ready')
            Get-Process haya-guard-service | Stop-Process -Force
            Check "$name`: the next start of the service installs it" (Until 60 { Test-Path "$data\updating" })
            # The rules on the PC stay while there is no service
            Check "$name`: the test address stays blocked meanwhile" ((Address 'nudity.testcategory.com') -in $null, '0.0.0.0')
            Check "$name`: the old version comes back" (Until 300 { -not (Test-Path "$data\updating") -and (Tell '"version"').version -eq $first })
            Start-Sleep 15
            Protected-As-Before "$name, after going back" $first
            $u = Updating
            Check "$name`: it says which one failed: $($u.state) $($u.other)" ($u.state -eq 'failed' -and $u.other -eq $version)
            Offer $name
            Check "$name`: it is not tried again" ((Updating).state -eq 'failed')
        }

        # A good one, by Update now
        Offer 'good'
        Check 'a newer version is ready' ((Updating).state -eq 'ready')
        Check 'Update now is accepted' ((Tell '"update_now"') -eq 'ok')
        if (Until 60 { (Get-Service HayaGuard).Status -eq 'Stopped' -and (Test-Path "$data\updating") }) {
            # Its program may be the file that is being replaced. Then it can't start, which proves nothing: try again
            $codes = @()
            while ((Test-Path "$data\updating") -and $codes -notcontains 3) {
                try { Native { & $exe --remove }; $codes += $LASTEXITCODE } catch { Start-Sleep -Milliseconds 100 }
            }
            Check "nothing is removed while an update runs: $codes" ($codes -contains 3 -and $codes -notcontains 0)
        } else { Check 'the service stops for the update' $false }
        Check 'the new version runs' (Until 300 { -not (Test-Path "$data\updating") -and (Tell '"version"').version -eq '90.0.3' })
        Start-Sleep 15
        Protected-As-Before 'after the update' '90.0.3'
        Check 'it says that it was updated' ((Updating).state -eq 'updated')
        Check 'the repair task is there' ([bool](Get-ScheduledTask 'Haya Guard Repair' -ErrorAction SilentlyContinue))

        # A setup that is killed after it stopped the service. Its children too, or the last one would go on
        $p = Start-Process "$Updates\feed\Haya-Guard-Setup-90.0.3.exe" '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -PassThru
        $stopped = Until 60 { (Get-Service HayaGuard).Status -eq 'Stopped' }
        Native { taskkill.exe /F /T /IM Haya-Guard-Setup-90.0.3.exe; taskkill.exe /F /T /IM Haya-Guard-Setup-90.0.3.tmp } | Out-Null
        Check 'setup is killed while the service is stopped' ($stopped -and (Get-Service HayaGuard).Status -eq 'Stopped')
        Native { & $exe --remove }
        Check "nothing is removed then either: $LASTEXITCODE" ($LASTEXITCODE -eq 3)
        Check 'the repair task starts the service again' (Until 1080 { (Get-Service HayaGuard).Status -eq 'Running' })
        Start-Sleep 15
        Remove-Item "$data\updating" -ErrorAction SilentlyContinue   # by now it means nothing; the check below looks for it
        Protected-As-Before 'after the killed setup' '90.0.3'
    } finally { Stop-Process -Id $web.Id -Force -ErrorAction SilentlyContinue }
}
# Without the service there is nothing left to ask, so only the files go here. The window's question is tested separately.
function Remove-Files {
    $dir = "$env:ProgramFiles\Haya Guard"
    Remove-Item $dir -Recurse -Force; Remove-Item "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Haya Guard.lnk"
    Get-ChildItem HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall | Where-Object { $_.GetValue('DisplayName') -eq 'Haya Guard' } | Remove-Item
}

# Settings of the owner that the app has to work with and give back: fixed DNS servers and a browser policy
$adapter = (Get-NetRoute -DestinationPrefix 0.0.0.0/0 | Sort-Object RouteMetric | Select-Object -First 1).InterfaceIndex
Set-DnsClientServerAddress -InterfaceIndex $adapter -ServerAddresses 8.8.8.8, 9.9.9.9
New-Item HKLM:\SOFTWARE\Policies\Google\Chrome -Force | Out-Null
New-ItemProperty HKLM:\SOFTWARE\Policies\Google\Chrome -Name IncognitoModeAvailability -Value 0 -PropertyType DWord -Force | Out-Null
New-ItemProperty HKLM:\SOFTWARE\Policies\Google\Chrome -Name DnsOverHttpsMode -Value automatic -PropertyType String -Force | Out-Null

Check 'online before' (Online)
$before = @(Snapshot)
Install
Clear-DnsClientCache
Check 'a normal site opens' (Online)
Check 'the test address is blocked' ((Address 'nudity.testcategory.com') -in $null, '0.0.0.0')
Check 'another DNS server cannot be asked' (-not (Address 'example.com' '8.8.8.8'))

# Change what the app put in place: it has to come back by itself
Set-DnsClientServerAddress -InterfaceIndex $adapter -ServerAddresses 8.8.8.8
Remove-ItemProperty HKLM:\SOFTWARE\Policies\Google\Chrome -Name DnsOverHttpsMode
Start-Sleep 20
Check 'DNS repairs itself' ((Get-DnsClientServerAddress -InterfaceIndex $adapter -AddressFamily IPv4).ServerAddresses -notcontains '8.8.8.8')
Check 'browser settings repair themselves' ((Get-ItemProperty HKLM:\SOFTWARE\Policies\Google\Chrome).DnsOverHttpsMode -eq 'off')
Get-Process haya-guard-service | Stop-Process -Force; Start-Sleep 6
Check 'the service comes back after a crash' ([bool](Get-Process haya-guard-service -ErrorAction SilentlyContinue))

Install   # an update over itself
if ($Updates) { Try-Updates }
Remove-App
Remove-Files
Clear-DnsClientCache
Compare-With $before 'after removing'
Check 'online after' (Online)
"$failed failed"
exit [int]($failed -gt 0)
