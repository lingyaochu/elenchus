[CmdletBinding()]
param(
    [string]$Version = $env:ELENCHUS_VERSION,
    [string]$InstallDir = $env:ELENCHUS_INSTALL_DIR,
    [string[]]$Harness = @(),
    [string[]]$Dir = @()
)

$ErrorActionPreference = 'Stop'

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
} catch {
    # Ignore on platforms/runtimes where SecurityProtocol is not applicable.
}

$Repo = if ($env:ELENCHUS_REPO) { $env:ELENCHUS_REPO } else { 'lingyaochu/elenchus' }
if (-not $Version) { $Version = 'latest' }
if (-not $InstallDir) {
    if ($env:LOCALAPPDATA) {
        $InstallDir = Join-Path (Join-Path $env:LOCALAPPDATA 'elenchus') 'bin'
    } elseif ($env:USERPROFILE) {
        $InstallDir = Join-Path (Join-Path $env:USERPROFILE '.local') 'bin'
    } else {
        throw 'Cannot determine install directory; pass -InstallDir <path>.'
    }
}

if ($Harness.Count -eq 0 -and $env:ELENCHUS_HARNESS) {
    $Harness = $env:ELENCHUS_HARNESS.Split(',') | ForEach-Object { $_.Trim() } | Where-Object { $_ }
}
if ($Dir.Count -eq 0 -and $env:ELENCHUS_SKILL_DIR) {
    $Dir = $env:ELENCHUS_SKILL_DIR.Split(';') | ForEach-Object { $_.Trim() } | Where-Object { $_ }
}

$Arch = $env:PROCESSOR_ARCHITECTURE
if ($Arch -notin @('AMD64', 'x86_64')) {
    throw "Unsupported Windows architecture: $Arch (build from source with: cargo install --git https://github.com/$Repo)"
}

$Target = 'x86_64-pc-windows-msvc'
$Archive = "elenchus-$Target.zip"

if ($env:ELENCHUS_RELEASE_BASE_URL) {
    $BaseUrl = $env:ELENCHUS_RELEASE_BASE_URL.TrimEnd('/')
} elseif ($Version -eq 'latest') {
    $BaseUrl = "https://github.com/$Repo/releases/latest/download"
} else {
    $Tag = if ($Version.StartsWith('v')) { $Version } else { "v$Version" }
    $BaseUrl = "https://github.com/$Repo/releases/download/$Tag"
}

$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("elenchus-install-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

try {
    $ArchivePath = Join-Path $TmpDir $Archive
    $SumsPath = Join-Path $TmpDir 'SHA256SUMS.txt'

    Write-Host "Downloading $Archive..."
    Invoke-WebRequest -UseBasicParsing -Uri "$BaseUrl/$Archive" -OutFile $ArchivePath
    Invoke-WebRequest -UseBasicParsing -Uri "$BaseUrl/SHA256SUMS.txt" -OutFile $SumsPath

    $ExpectedSha = $null
    foreach ($line in Get-Content -Path $SumsPath) {
        $parts = $line.Trim() -split '\s+', 2
        if ($parts.Length -eq 2) {
            $name = $parts[1].TrimStart('*')
            if ($name -eq $Archive) {
                $ExpectedSha = $parts[0].ToLowerInvariant()
                break
            }
        }
    }
    if (-not $ExpectedSha) {
        throw "Checksum entry for $Archive not found in SHA256SUMS.txt"
    }

    $ActualSha = (Get-FileHash -Path $ArchivePath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($ActualSha -ne $ExpectedSha) {
        throw "SHA256 mismatch for $Archive`n  expected: $ExpectedSha`n  actual:   $ActualSha"
    }

    $ExtractDir = Join-Path $TmpDir 'extract'
    Expand-Archive -Path $ArchivePath -DestinationPath $ExtractDir -Force

    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    $BinPath = Join-Path $InstallDir 'elenchus.exe'
    Move-Item -Path (Join-Path $ExtractDir 'elenchus.exe') -Destination $BinPath -Force

    Write-Host "Installed: $BinPath"

    $UserPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $Entries = @()
    if ($UserPath) {
        $Entries = $UserPath.Split(';') | Where-Object { $_ -ne '' }
    }
    $NormalizedInstall = $InstallDir.TrimEnd('\')
    $HasEntry = $false
    foreach ($entry in $Entries) {
        if ($entry.TrimEnd('\').Equals($NormalizedInstall, [System.StringComparison]::OrdinalIgnoreCase)) {
            $HasEntry = $true
            break
        }
    }
    if (-not $HasEntry) {
        $NewUserPath = if ($UserPath) { "$UserPath;$InstallDir" } else { $InstallDir }
        [Environment]::SetEnvironmentVariable('Path', $NewUserPath, 'User')
        $env:Path = "$InstallDir;$env:Path"
        Write-Host "Added $InstallDir to User PATH (restart open terminals to pick it up)."
    }

    $SkillArgs = @()
    foreach ($h in $Harness) {
        $SkillArgs += '--harness'
        $SkillArgs += $h
    }
    foreach ($d in $Dir) {
        $SkillArgs += '--dir'
        $SkillArgs += $d
    }

    if ($SkillArgs.Count -gt 0) {
        & $BinPath skill-install @SkillArgs
        if ($LASTEXITCODE -ne 0) {
            exit $LASTEXITCODE
        }
    } else {
        Write-Host 'Next: install the agent skill with:'
        Write-Host '  elenchus skill-install --harness <agents|antigravity|claude|codex|deepseek-harness|pi>'
    }
} finally {
    Remove-Item -Recurse -Force -Path $TmpDir -ErrorAction SilentlyContinue
}
