param(
    [int]$WaitForPid = 0
)

$ErrorActionPreference = 'Stop'
$updaterPath = $PSCommandPath
$repo = 'Dandusnehith/TealPlus'
$apiHeaders = @{
    'Accept' = 'application/vnd.github+json'
    'User-Agent' = 'TealPlus-Installer'
}

$release = Invoke-RestMethod -Headers $apiHeaders -Uri "https://api.github.com/repos/$repo/releases/latest"
$archiveAsset = $release.assets | Where-Object { $_.name -eq 'teal-windows-x64.zip' } | Select-Object -First 1
$checksumAsset = $release.assets | Where-Object { $_.name -eq 'teal-windows-x64.zip.sha256' } | Select-Object -First 1
if (-not $archiveAsset -or -not $checksumAsset) {
    throw 'The latest Teal release is missing its Windows archive or SHA-256 checksum.'
}

$work = Join-Path ([IO.Path]::GetTempPath()) ("teal-install-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $archive = Join-Path $work 'teal-windows-x64.zip'
    $checksumFile = Join-Path $work 'teal-windows-x64.zip.sha256'
    Invoke-WebRequest -Headers $apiHeaders -Uri $archiveAsset.browser_download_url -OutFile $archive
    Invoke-WebRequest -Headers $apiHeaders -Uri $checksumAsset.browser_download_url -OutFile $checksumFile

    $checksumLine = (Get-Content -LiteralPath $checksumFile -Raw).Trim()
    if ($checksumLine -notmatch '^([a-fA-F0-9]{64})\s+\*?teal-windows-x64\.zip$') {
        throw 'The release checksum file has an invalid format.'
    }
    $expectedHash = $Matches[1].ToLowerInvariant()
    $actualHash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actualHash -ne $expectedHash) {
        throw 'Teal release SHA-256 verification failed. The downloaded executable was not installed.'
    }

    if ($WaitForPid -gt 0) {
        $deadline = (Get-Date).AddMinutes(2)
        while (Get-Process -Id $WaitForPid -ErrorAction SilentlyContinue) {
            if ((Get-Date) -gt $deadline) {
                throw 'Timed out waiting for the running Teal process to exit.'
            }
            Start-Sleep -Milliseconds 400
        }
    }

    $expanded = Join-Path $work 'expanded'
    Expand-Archive -LiteralPath $archive -DestinationPath $expanded
    $executable = Join-Path $expanded 'teal.exe'
    if (-not (Test-Path -LiteralPath $executable -PathType Leaf)) {
        throw 'The verified release archive did not contain teal.exe.'
    }

    $installDir = Join-Path $env:LOCALAPPDATA 'Teal+\bin'
    New-Item -ItemType Directory -Path $installDir -Force | Out-Null
    $destination = Join-Path $installDir 'teal.exe'
    $staged = Join-Path $installDir 'teal.exe.new'
    Copy-Item -LiteralPath $executable -Destination $staged -Force
    Move-Item -LiteralPath $staged -Destination $destination -Force

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $pathEntries = @($userPath -split ';' | Where-Object { $_ })
    if (-not ($pathEntries | Where-Object { $_.TrimEnd('\') -ieq $installDir.TrimEnd('\') })) {
        $newUserPath = (@($pathEntries) + $installDir) -join ';'
        [Environment]::SetEnvironmentVariable('Path', $newUserPath, 'User')
    }

    Write-Output "Teal $($release.tag_name) installed at $destination"
    Write-Output 'Open a new terminal to use teal. Existing SDKs and projects were not changed.'
}
finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
    if ($updaterPath -and
        (Split-Path -Parent $updaterPath) -ieq [IO.Path]::GetTempPath().TrimEnd('\') -and
        (Split-Path -Leaf $updaterPath) -like 'teal-update-*.ps1') {
        Remove-Item -LiteralPath $updaterPath -Force -ErrorAction SilentlyContinue
    }
}
