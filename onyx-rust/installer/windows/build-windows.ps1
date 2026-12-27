# ONYX RUST - build the real single-file per-user installer (TEAM29).
#
# Builds the installer binary with cargo (approved icon + version info
# + asInvoker manifest embedded by build.rs), stages the payload
# (onyx-rust.exe + approved icon + onyx-rust-win-host.exe if present),
# and packs it into ONE file OnyxRustSetup.exe via the installer's own
# --make-installer mode (hash-verified overlay; see src/lib.rs).
# Output: staging folder + zip + payload-manifest.json + SHA256SUMS.txt.
#
# Hard refusals (explicit failure, nothing produced):
#   - browser exe does not embed Abdullah's chrome UI
#     (onyx-browser-ui.html markers; TEAM29 shipped the temporary
#     egui shell instead). -AllowMissingChromeUi waives this ONLY to
#     gather CI install/screenshot evidence; the manifest then says
#     chromeUiGate=waived + doNotShip=true and the CI gate step
#     (ci/check_chrome_ui_gate.py) still fails the job.
#   - no onyx-rust.exe in -BrowserBuildDir, empty, or not a PE (no MZ).
#   - version is not four numeric components.
#   - approved icon missing or SHA-256 differs from the pinned hash.
#   - built OnyxRustSetup.exe fails its own --self-test / --inspect.
#
# -WhatIf validates inputs and prints the plan, writing nothing.
# This script never installs, never touches Brave/Chrome, never
# publishes, and does not sign (signed=false in the manifest).
[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [Parameter(Mandatory = $true)][string]$BrowserBuildDir,
    [Parameter(Mandatory = $true)][string]$Version,
    [ValidateSet('stable', 'beta', 'dev', 'nightly')]
    [string]$Channel = 'stable',
    [string]$OutputDir = (Join-Path $PSScriptRoot 'out'),
    [switch]$Force,
    [switch]$AllowMissingChromeUi,
    # Native shell payload: Chromium UI as-is; gate checks native
    # host markers instead of the retired custom chrome UI markers.
    [switch]$NativeShell
)
$ErrorActionPreference = 'Stop'

function Assert-PeFile([string]$Path, [string]$What) {
    $item = Get-Item -LiteralPath $Path
    if ($item.Length -lt 2) {
        throw "REFUSED: $What is empty/truncated: $Path"
    }
    $stream = [System.IO.File]::OpenRead($Path)
    try {
        $b0 = $stream.ReadByte(); $b1 = $stream.ReadByte()
    } finally {
        $stream.Dispose()
    }
    if ($b0 -ne 0x4D -or $b1 -ne 0x5A) {   # 'M','Z'
        throw "REFUSED: $What is not a Windows PE executable (no MZ header): $Path"
    }
}

# ---- Validate inputs first: -WhatIf must fail the same way. ----
if ($Version -notmatch '^\d+\.\d+\.\d+\.\d+$') {
    throw "REFUSED: Version must be four numeric components, got: $Version"
}
$browserExe = Join-Path $BrowserBuildDir 'onyx-rust.exe'
if (-not (Test-Path -LiteralPath $browserExe -PathType Leaf)) {
    throw "REFUSED: browser executable not found: $browserExe (no real browser binary, no installer)"
}
Assert-PeFile $browserExe 'browser executable'

# Abdullah chrome UI gate: markers of onyx-browser-ui.html must be
# embedded in the exe the shortcut opens. Keep in sync with
# ci/check_chrome_ui_gate.py MARKERS / FORBIDDEN_MARKERS.
$chromeUiMarkers = if ($NativeShell) {
    @('NATIVE_SHELL', 'ONYX Shields', 'onyx://shields/', 'INTERNAL_EXT loaded-from-app-dir', 'SEED_PROFILE', 'silent-debugger-extension-api')
} else {
    @(
        '<title>Onyx Rust – Browser Chrome</title>',
        '--cream:#efe4c4',
        '--gold:#f5c23d',
        'class="tabbar"',
        'class="omnibox"',
        'ONYX RUST <svg class="i"><use href="#diamond"/>'
    )
}
$browserBytes = [System.IO.File]::ReadAllBytes($browserExe)
$browserText = [System.Text.Encoding]::UTF8.GetString($browserBytes)
# CEF sandbox model: onyx-rust.exe is CEF bootstrap, the host+UI is
# onyx-rust.dll next to it; markers are checked in the DLL then.
$hostDll = Join-Path $BrowserBuildDir 'onyx-rust.dll'
$hasCefRuntime = (Test-Path -LiteralPath $hostDll -PathType Leaf) -and
    (Test-Path -LiteralPath (Join-Path $BrowserBuildDir 'libcef.dll') -PathType Leaf)
if ($hasCefRuntime) {
    $browserText = [System.Text.Encoding]::UTF8.GetString(
        [System.IO.File]::ReadAllBytes($hostDll))
    foreach ($required in @('libcef.dll', 'chrome_elf.dll', 'resources.pak',
                            'icudtl.dat', 'locales\ar.pak', 'locales\en-US.pak')) {
        if (-not (Test-Path -LiteralPath (Join-Path $BrowserBuildDir $required) -PathType Leaf)) {
            throw "REFUSED: CEF runtime incomplete, missing $required in $BrowserBuildDir"
        }
    }
}
$missingMarkers = @($chromeUiMarkers | Where-Object { -not $browserText.Contains($_) })
$hasTempShell = $browserText.Contains('Core slice 1 shell — Chromium engine not wired yet')
$chromeUiGate = 'pass'
if ($missingMarkers.Count -gt 0 -or $hasTempShell) {
    if (-not $AllowMissingChromeUi) {
        throw "REFUSED: browser executable does not embed Abdullah's chrome UI (missing $($missingMarkers.Count)/$($chromeUiMarkers.Count) markers, temporaryShell=$hasTempShell): $browserExe. Package the CEF host build that embeds chrome_ui_html.h, or pass -AllowMissingChromeUi for CI evidence only (manifest doNotShip=true, CI gate still fails)."
    }
    $chromeUiGate = 'waived'
    Write-Host "WARNING: chrome UI gate WAIVED (-AllowMissingChromeUi): missing $($missingMarkers.Count)/$($chromeUiMarkers.Count) markers, temporaryShell=$hasTempShell. Evidence package only, doNotShip=true."
}
if ($NativeShell) {
    foreach ($required in @('policy-native-host.exe', 'internal-ext\manifest.json', 'internal-ext\sw.js', 'internal-ext\content.js')) {
        if (-not (Test-Path -LiteralPath (Join-Path $BrowserBuildDir $required) -PathType Leaf)) {
            throw "REFUSED: native distribution payload incomplete, missing $required in $BrowserBuildDir"
        }
    }
    Assert-PeFile (Join-Path $BrowserBuildDir 'policy-native-host.exe') 'policy native host'
}
$winHostExe = Join-Path $BrowserBuildDir 'onyx-rust-win-host.exe'
$hasWinHost = Test-Path -LiteralPath $winHostExe -PathType Leaf
if ($hasWinHost) { Assert-PeFile $winHostExe 'win-host executable' }

$installerDir = Split-Path -Parent $PSScriptRoot
if (-not (Test-Path -LiteralPath (Join-Path $installerDir 'Cargo.toml') -PathType Leaf)) {
    throw "REFUSED: installer Cargo.toml not found next to windows/: $installerDir"
}

# Approved icon: hash-pinned, shipped as-is, never modified.
$expectedIconHash = '83d438a861c0f85a8c638c5a458a82a6a285f0ecd94d81e0a277e165166a2751'
$icon = Join-Path $PSScriptRoot 'onyx-rust-icon.ico'
if (-not (Test-Path -LiteralPath $icon -PathType Leaf)) {
    throw "REFUSED: approved icon not found: $icon"
}
$iconHash = (Get-FileHash -LiteralPath $icon -Algorithm SHA256).Hash.ToLower()
if ($iconHash -ne $expectedIconHash) {
    throw 'REFUSED: approved icon hash mismatch. Icon changes need an explicit decision, not a silent rebuild.'
}
$assetsIcon = Join-Path (Split-Path -Parent $installerDir) 'assets\onyx-rust-icon.ico'
if (Test-Path -LiteralPath $assetsIcon -PathType Leaf) {
    $assetsHash = (Get-FileHash -LiteralPath $assetsIcon -Algorithm SHA256).Hash.ToLower()
    if ($assetsHash -ne $expectedIconHash) {
        throw 'REFUSED: assets/onyx-rust-icon.ico differs from the approved pinned icon.'
    }
}

$packageName = "OnyxRust-$Version-$Channel"
$staging = Join-Path $OutputDir $packageName
$zipPath = "$staging.zip"
$setupName = 'OnyxRustSetup.exe'

if (-not $PSCmdlet.ShouldProcess($staging, "Build $setupName (per-user installer) for ONYX RUST $Version ($Channel)")) {
    Write-Host "WhatIf: inputs valid (browser exe, version, icon hash, win-host present=$hasWinHost, chromeUiGate=$chromeUiGate). Would build the installer with cargo and pack $setupName into $staging and $zipPath. Nothing written."
    return
}

# ---- Build the installer binary (icon/version/manifest embedded). ----
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo) {
    throw 'REFUSED: cargo not found on PATH; install Rust (stable, MSVC toolchain) on the runner first.'
}
& cargo build --release --offline -j 2 --manifest-path (Join-Path $installerDir 'Cargo.toml')
if ($LASTEXITCODE -ne 0) {
    throw "cargo build failed with exit code $LASTEXITCODE"
}
$targetDir = $env:CARGO_TARGET_DIR
if (-not $targetDir) { $targetDir = Join-Path $installerDir 'target' }
$builtInstaller = Join-Path $targetDir 'release\onyx-rust-installer.exe'
if (-not (Test-Path -LiteralPath $builtInstaller -PathType Leaf)) {
    throw "REFUSED: cargo succeeded but installer binary not found: $builtInstaller"
}
Assert-PeFile $builtInstaller 'built installer binary'

# ---- Stage output (guarded overwrite of our own folder only). ----
if ((Test-Path -LiteralPath $staging) -or (Test-Path -LiteralPath $zipPath)) {
    if (-not $Force) {
        throw "REFUSED: output already exists (use -Force to overwrite): $staging"
    }
    $outputFull = [System.IO.Path]::GetFullPath($OutputDir)
    $stagingFull = [System.IO.Path]::GetFullPath($staging)
    if ((Split-Path -Parent $stagingFull) -ne $outputFull -or
        (Split-Path -Leaf $stagingFull) -ne $packageName) {
        throw "REFUSED: refusing to delete unexpected path: $stagingFull"
    }
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
    if (Test-Path -LiteralPath $zipPath) { Remove-Item -LiteralPath $zipPath -Force }
}
New-Item -ItemType Directory -Force -Path $staging | Out-Null
$payloadDir = Join-Path $staging 'payload'
New-Item -ItemType Directory -Force -Path $payloadDir | Out-Null
Copy-Item -LiteralPath $browserExe -Destination (Join-Path $payloadDir 'onyx-rust.exe')
Copy-Item -LiteralPath $icon -Destination (Join-Path $payloadDir 'onyx-rust-icon.ico')
if ($hasWinHost) {
    Copy-Item -LiteralPath $winHostExe -Destination (Join-Path $payloadDir 'onyx-rust-win-host.exe')
}
$payloadFiles = @('onyx-rust.exe', 'onyx-rust-icon.ico')
if ($hasWinHost) { $payloadFiles += 'onyx-rust-win-host.exe' }
if ($hasCefRuntime) {
    # Full CEF runtime (host DLL, libcef, paks, locales) recursively;
    # build junk (.pdb/.lib/.exp) never ships.
    $browserRoot = (Resolve-Path $BrowserBuildDir).Path
    foreach ($file in Get-ChildItem -LiteralPath $browserRoot -Recurse -File) {
        if ($file.Extension -in @('.pdb', '.lib', '.exp', '.ilk')) { continue }
        $rel = $file.FullName.Substring($browserRoot.Length).TrimStart('\')
        if ($rel -in @('onyx-rust.exe', 'onyx-rust-icon.ico', 'onyx-rust-win-host.exe')) { continue }
        $dest = Join-Path $payloadDir $rel
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dest) | Out-Null
        Copy-Item -LiteralPath $file.FullName -Destination $dest
        $payloadFiles += ($rel -replace '\\', '/')
    }
}

# ---- Pack the single-file installer and prove it. ----
$setupPath = Join-Path $staging $setupName
& $builtInstaller --make-installer $payloadDir $setupPath --version $Version --channel $Channel
if ($LASTEXITCODE -ne 0) { throw "--make-installer failed with exit code $LASTEXITCODE" }
& $setupPath --self-test
if ($LASTEXITCODE -ne 0) { throw "built $setupName failed --self-test" }
& $setupPath --inspect | Out-Host
if ($LASTEXITCODE -ne 0) { throw "built $setupName failed --inspect" }
Remove-Item -LiteralPath $payloadDir -Recurse -Force

# ---- Manifest + hashes + zip. ----
$files = @()
foreach ($name in @($setupName)) {
    $path = Join-Path $staging $name
    $files += [ordered]@{
        name   = $name
        sha256 = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLower()
        size   = (Get-Item -LiteralPath $path).Length
    }
}
$manifest = [ordered]@{
    product      = 'ONYX RUST'
    version      = $Version
    channel      = $Channel
    createdUtc   = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
    signed       = $false
    scope        = 'per-user (no admin/UAC; system-level not implemented)'
    installPath  = 'C:\Users\<user>\AppData\Local\ONYX\ONYX-RUST (confirmed default on C; installer refuses other roots)'
    chromeUiGate = $chromeUiGate
    doNotShip    = ($chromeUiGate -ne 'pass')
    setupExeMode = 'real single-file installer, embedded hash-verified payload'
    payloadFiles = $payloadFiles
    cefRuntime   = $hasCefRuntime
    cefModel     = $(if ($NativeShell) { 'onyx-rust.exe = CEF bootstrap rebranded ONYX RUST (sandbox on), loads onyx-rust.dll (native Chromium shell + Rust Shields + internal-ext tab policy via policy-native-host.exe Native Messaging; installer seeds profile + writes NM manifest; no default-browser registration)' } elseif ($hasCefRuntime) { 'onyx-rust.exe = CEF bootstrap (sandbox on), loads onyx-rust.dll (stage7 host + Abdullah chrome UI)' } else { 'no CEF runtime in payload' })
    icon         = [ordered]@{ path = 'onyx-rust-icon.ico (embedded in payload and setup resources)'; sha256 = $iconHash }
    files        = $files
    manifestNote = 'payload-manifest.json and SHA256SUMS.txt are not listed in files.'
}
$manifestJson = $manifest | ConvertTo-Json -Depth 5
[System.IO.File]::WriteAllText(
    (Join-Path $staging 'payload-manifest.json'),
    $manifestJson,
    (New-Object System.Text.UTF8Encoding($false)))
$sums = foreach ($entry in $files) { "$($entry.sha256)  $($entry.name)  $($entry.size) bytes" }
[System.IO.File]::WriteAllText(
    (Join-Path $staging 'SHA256SUMS.txt'),
    ($sums -join "`n") + "`n",
    (New-Object System.Text.UTF8Encoding($false)))

Compress-Archive -Path (Join-Path $staging '*') -DestinationPath $zipPath
$zipHash = (Get-FileHash -LiteralPath $zipPath -Algorithm SHA256).Hash.ToLower()

Write-Host 'ONYX RUST per-user installer built (not signed, not installed, not published):'
Write-Host "  setup  : $setupPath"
Write-Host "  staging: $staging"
Write-Host "  zip    : $zipPath"
Write-Host "  zip sha256: $zipHash"
[pscustomobject]@{
    StagingDir = $staging
    SetupPath  = $setupPath
    ZipPath    = $zipPath
    ZipSha256  = $zipHash
    Version    = $Version
    Channel    = $Channel
    HasWinHost = $hasWinHost
    ChromeUiGate = $chromeUiGate
}
