# Installs or updates Haya Guard: downloads the latest release's setup, checks it and starts it.
#
#   irm https://raw.githubusercontent.com/MrErrorSan/haya-guard/main/install.ps1 | iex

# In a script block, so nothing leaks into the session that runs this, and a cut-off download runs nothing.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'   # Windows PowerShell downloads far slower with its progress bar
    $repo = 'MrErrorSan/haya-guard'

    if ([Environment]::OSVersion.Version.Build -lt 19041) { throw 'Haya Guard needs Windows 10 version 2004 or later, or Windows 11.' }
    try {
        $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest"
    } catch {
        # Most often GitHub's limit of 60 questions an hour from one address.
        throw "Couldn't ask GitHub for the latest release. Try again in an hour, or download the setup from https://github.com/$repo/releases/latest"
    }
    $version = $release.tag_name -replace '^v', ''
    if (-not $version) { throw "Couldn't find the latest release. See https://github.com/$repo/releases" }

    $name = "Haya-Guard-Setup-$version.exe"
    # GitHub's own checksum of the file: the release has no list of them.
    $digest = ($release.assets | Where-Object { $_.name -eq $name }).digest
    if ($digest -notmatch '^sha256:[0-9a-f]{64}$') { throw "The release has no checksum for $name. Nothing was installed." }

    $folder = Join-Path ([IO.Path]::GetTempPath()) "haya-guard-$([guid]::NewGuid())"
    New-Item -ItemType Directory $folder | Out-Null
    try {
        Write-Host "Downloading Haya Guard $version"
        try {
            Invoke-WebRequest -UseBasicParsing "https://github.com/$repo/releases/download/v$version/$name" -OutFile "$folder\$name"
        } catch {
            # Not its own text, which can be GitHub's whole error page.
            throw "Couldn't download $name. Nothing was installed."
        }
        if ("sha256:$((Get-FileHash -Algorithm SHA256 "$folder\$name").Hash)" -ne $digest) {
            throw "The download doesn't match its checksum. Nothing was installed; try again."
        }

        # Not silent: its pages say what it does, and whether protection is really on at the end.
        Write-Host 'Starting the setup. It protects the whole PC, so Windows asks for an administrator first.'
        try {
            # Not -Wait: that would also wait for the app the setup starts.
            $setup = Start-Process "$folder\$name" -PassThru
        } catch {
            throw "The setup didn't start, because Windows didn't get permission or blocked it. Nothing was installed. To try again, run the command again and choose Yes."
        }
        $setup.WaitForExit()
        if ($setup.ExitCode) { throw "The setup didn't finish (code $($setup.ExitCode))." }
        # Not "is installed": the setup also ends this way when protection couldn't be turned on, and its last page says so.
        Write-Host 'The setup has finished. Open Haya Guard from the Start menu to see whether protection is on.'
    } finally {
        Remove-Item -Recurse -Force $folder -ErrorAction Ignore
    }
}
