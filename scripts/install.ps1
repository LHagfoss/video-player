# video-player installer for Windows
#
# Usage:
#   irm https://raw.githubusercontent.com/LHagfoss/video-player/main/scripts/install.ps1 | iex
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/LHagfoss/video-player/main/scripts/install.ps1))) -Version 0.1.0
#
# Options:
#   -Version 0.1.0   Install a specific release (or $env:VIDEO_PLAYER_VERSION)
#   -NoCli           Do not add the install directory to user PATH (or $env:VIDEO_PLAYER_NO_CLI = "1")
#
# Environment:
#   $env:VIDEO_PLAYER_INSTALL_ARTIFACTS = "<dir>"  Install from a local directory containing
#                                                  release assets and SHA256SUMS instead of GitHub.

param(
    [switch]$NoCli,
    [string]$Version = $env:VIDEO_PLAYER_VERSION
)

$ErrorActionPreference = 'Stop'

$Repo = "LHagfoss/video-player"
$CliName = "video-player.exe"
$AddToPath = -not ($NoCli -or $env:VIDEO_PLAYER_NO_CLI -eq "1")
$Artifacts = $env:VIDEO_PLAYER_INSTALL_ARTIFACTS

function Write-Info ($Message) {
    Write-Host "==> " -ForegroundColor Cyan -NoNewline
    Write-Host $Message
}

function Write-Success ($Message) {
    Write-Host "==> " -ForegroundColor Green -NoNewline
    Write-Host $Message
}

function Write-Warn ($Message) {
    Write-Host "Warning: " -ForegroundColor Yellow -NoNewline
    Write-Host $Message
}

function Write-Err ($Message) {
    Write-Host "Error: " -ForegroundColor Red -NoNewline
    Write-Host $Message
    exit 1
}

if ($Version) {
    $Version = $Version -replace '^v', ''
    if ($Version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$') {
        Write-Err "-Version must look like 0.1.0, not $Version"
    }
}

$Arch = $env:PROCESSOR_ARCHITECTURE
if ($Arch -eq "ARM64") {
    Write-Warn "Windows ARM64 detected; using x64 binary via emulation."
} elseif ($Arch -ne "AMD64") {
    Write-Warn "Detected architecture $Arch. video-player targets x64 on Windows."
}

$LatestTag = $null
if ($Artifacts) {
    if (-not (Test-Path -PathType Container $Artifacts)) {
        Write-Err "VIDEO_PLAYER_INSTALL_ARTIFACTS=$Artifacts is not a directory."
    }
    $Artifacts = (Resolve-Path $Artifacts).Path
    $LatestTag = "(local artifacts)"
    Write-Info "Installing from local artifacts in $Artifacts"
} elseif ($Version) {
    $LatestTag = "v$Version"
    Write-Info "Installing release $LatestTag..."
} else {
    Write-Info "Fetching latest release from GitHub ($Repo)..."
    try {
        $Release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers @{ "User-Agent" = "video-player-installer" }
        $LatestTag = $Release.tag_name
    } catch {
        try {
            $Req = [System.Net.WebRequest]::Create("https://github.com/$Repo/releases/latest")
            $Req.AllowAutoRedirect = $true
            $Resp = $Req.GetResponse()
            $LatestUrl = $Resp.ResponseUri.AbsoluteUri
            $LatestTag = $LatestUrl.Substring($LatestUrl.LastIndexOf('/') + 1)
            $Resp.Close()
        } catch {
            Write-Err "Could not retrieve the latest release information from GitHub."
        }
    }
    if (-not $LatestTag -or $LatestTag -eq "latest" -or $LatestTag -eq "releases") {
        Write-Err "Failed to determine latest release tag."
    }
    Write-Info "Latest release: $LatestTag"
}

function Get-Asset ($Name, $Destination) {
    if ($Artifacts) {
        $Source = Join-Path $Artifacts $Name
        if (-not (Test-Path -PathType Leaf $Source)) { throw "$Name is not in $Artifacts" }
        Copy-Item -Path $Source -Destination $Destination -Force
    } else {
        Invoke-WebRequest -Uri "https://github.com/$Repo/releases/download/$LatestTag/$Name" -OutFile $Destination -UseBasicParsing
    }
}

$TempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("video_player_install_" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $TempDir -Force | Out-Null

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

    $ManifestPath = Join-Path $TempDir "SHA256SUMS"
    Write-Info "Downloading SHA256SUMS..."
    try {
        Get-Asset "SHA256SUMS" $ManifestPath
    } catch {
        Write-Err "Could not download SHA256SUMS for $LatestTag; refusing to install an unverified download."
    }

    $ManifestMap = @{}
    foreach ($Line in (Get-Content -Path $ManifestPath)) {
        $Trimmed = $Line.Trim()
        if (-not $Trimmed) { continue }
        $Parts = $Trimmed -split '\s+', 2
        if ($Parts.Count -eq 2) {
            $Hash = $Parts[0].ToLowerInvariant()
            $Name = $Parts[1].TrimStart('*')
            $ManifestMap[$Name] = $Hash
        }
    }

    function Get-VerifiedAsset ($Name) {
        if (-not $ManifestMap.ContainsKey($Name)) {
            Write-Err "$Name is not listed in SHA256SUMS."
        }
        $Path = Join-Path $TempDir $Name
        Write-Info "Downloading $Name..."
        Get-Asset $Name $Path
        $Actual = (Get-FileHash -Path $Path -Algorithm SHA256).Hash.ToLowerInvariant()
        $Expected = $ManifestMap[$Name]
        if ($Actual -ne $Expected) {
            Write-Err "Checksum mismatch for $Name (expected $Expected, got $Actual)."
        }
        Write-Info "Verified SHA-256 for $Name"
        return $Path
    }

    $SetupAsset = $ManifestMap.Keys | Where-Object { $_ -match '^video-player-.*-windows-x64-setup\.exe$' } | Select-Object -First 1
    $ZipAsset = $ManifestMap.Keys | Where-Object { $_ -match '^video-player-.*-windows-x86_64\.zip$' } | Select-Object -First 1

    if (-not $SetupAsset -and -not $ZipAsset) {
        Write-Err "Release $LatestTag does not include a Windows build yet. Prebuilt Windows installers will be enabled once the Windows backend ships."
    }

    $InstallDir = Join-Path $env:LOCALAPPDATA "video-player"

    if ($SetupAsset) {
        $SetupPath = Get-VerifiedAsset $SetupAsset
        Write-Info "Running per-user installer $SetupAsset..."
        $Proc = Start-Process -FilePath $SetupPath -ArgumentList "/S" -Wait -PassThru
        if ($Proc.ExitCode -ne 0) {
            Write-Err "Installer exited with code $($Proc.ExitCode)."
        }
        Write-Success "Installed video-player to $InstallDir"
    } elseif ($ZipAsset) {
        $ZipPath = Get-VerifiedAsset $ZipAsset
        New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
        Expand-Archive -Path $ZipPath -DestinationPath $InstallDir -Force
        Write-Success "Extracted video-player to $InstallDir"
    }

    if ($AddToPath) {
        $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
        if (-not $UserPath) { $UserPath = "" }
        $Entries = $UserPath -split ';' | Where-Object { $_ -ne "" }
        if ($Entries -notcontains $InstallDir) {
            $NewPath = ($Entries + $InstallDir) -join ';'
            [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
            Write-Success "Added $InstallDir to your user PATH (restart your terminal to use '$CliName')."
        }
    }

    Write-Success "Done! Run 'video-player doctor --json' to verify."
} finally {
    if (Test-Path $TempDir) {
        Remove-Item -Path $TempDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
