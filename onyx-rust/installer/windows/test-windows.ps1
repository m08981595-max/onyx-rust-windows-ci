# ONYX RUST installer - Windows CI checks (TEAM29).
#
#   pwsh -NoProfile -File installer/windows/test-windows.ps1
#   pwsh -NoProfile -File installer/windows/test-windows.ps1 -PackageSmoke
#   pwsh -NoProfile -File installer/windows/test-windows.ps1 -PackageSmoke -RealInstall -BrowserBuildDir target\release
#
# Default checks install nothing:
#   1. Parse every .ps1 in this folder.
#   2. cargo test + release build of the installer crate.
#   3. Plain binary: --dry-run prints the plan; --execute/--self-test
#      refuse explicitly (no payload embedded); unknown/system-level
#      args refused.
#   4. build-windows.ps1 refuses missing/fake browser binary and bad
#      version; -WhatIf validates and writes nothing.
#   5. install/uninstall script -WhatIf changes nothing.
#
# -PackageSmoke additionally builds the real single-file installer
# OnyxRustSetup.exe into a temp folder and verifies staging/zip/
# manifest/hashes, --self-test/--inspect, embedded icon and version
# info. Without -BrowserBuildDir the built installer binary itself is
# the placeholder PE for onyx-rust.exe: packaging mechanics only, NOT
# a browser, and the output says so.
#
# -RealInstall additionally installs for real on this machine
# (per-user, --silent), verifies files/shortcuts/icon/registry,
# Application\version.txt + update-state.json (previous_version
# null on first install), a same-version reinstall over the live
# install with --wait-for-onyx-exit (rollback copy of the previous
# install under Application\rollback\<version>, User Data marker
# intact), runs
# the installed browser --version and win-host --self-test (real
# browser only), then uninstalls and verifies clean removal, user
# data preservation, and that Brave/Chrome sentinel paths are
# untouched; finally reinstalls and uninstalls with --delete-profile.
# Refuses to run if ONYX RUST is already installed here.
# Install path is the confirmed default on C only
# (C:\Users\<user>\AppData\Local\ONYX\ONYX-RUST); asserted for the
# root, installed exe, shortcut target and registry InstallLocation.
# -AllowMissingChromeUi forwards the build-windows waiver so CI can
# gather install/screenshot evidence while ci/check_chrome_ui_gate.py
# still fails the job; without it a browser exe lacking Abdullah's
# chrome UI markers is refused at packaging.
[CmdletBinding()]
param(
    [switch]$PackageSmoke,
    [switch]$RealInstall,
    [string]$BrowserBuildDir,
    [switch]$AllowMissingChromeUi
)
$ErrorActionPreference = 'Stop'
$installerDir = Split-Path -Parent $PSScriptRoot
$script:failures = 0
$testVersion = '0.1.0.0'

function Step([string]$Name, [scriptblock]$Body) {
    Write-Host "== $Name"
    try {
        & $Body
        Write-Host "[PASS] $Name"
    } catch {
        $script:failures++
        Write-Host "[FAIL] $Name : $($_.Exception.Message)"
    }
}
function Assert([bool]$Condition, [string]$Message) {
    if (-not $Condition) { throw $Message }
}
function Invoke-ExpectThrow([scriptblock]$Body, [string]$Pattern, [string]$What) {
    $threw = $false
    try { & $Body | Out-Null } catch {
        $threw = $true
        Assert ($_.Exception.Message -match $Pattern) `
            "$What threw, but message did not match /$Pattern/: $($_.Exception.Message)"
    }
    Assert $threw "$What should have thrown but succeeded"
}
function Invoke-Native([string]$Exe, [string[]]$Arguments) {
    $prev = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    try {
        $out = & $Exe @Arguments 2>&1 | Out-String
        return [pscustomobject]@{ Output = $out; ExitCode = $LASTEXITCODE }
    } finally { $ErrorActionPreference = $prev }
}
function Wait-Gone([string]$Path, [int]$Seconds) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Test-Path -LiteralPath $Path) -and (Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 500
    }
    return -not (Test-Path -LiteralPath $Path)
}

$tempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("onyx-installer-ci-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tempRoot | Out-Null
$onyxRoot = Join-Path $env:LOCALAPPDATA 'ONYX\ONYX-RUST'
if ($onyxRoot -notmatch '^C:[\\]Users[\\][^\\]+[\\]AppData[\\]Local[\\]ONYX[\\]ONYX-RUST$') {
    throw "REFUSED: install root is not the confirmed default path on C: $onyxRoot"
}
$onyxRootExistedBefore = Test-Path -LiteralPath $onyxRoot
$script:realInstallDone = $false

try {
    Step 'parse all PowerShell scripts' {
        foreach ($file in (Get-ChildItem -LiteralPath $PSScriptRoot -Filter '*.ps1')) {
            $tokens = $null; $errors = $null
            [void][System.Management.Automation.Language.Parser]::ParseFile(
                $file.FullName, [ref]$tokens, [ref]$errors)
            Assert ($errors.Count -eq 0) "$($file.Name) parse errors: $($errors[0].Message)"
            Write-Host "  parsed $($file.Name)"
        }
    }

    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        throw 'cargo not found on PATH; install Rust (stable, MSVC) on the runner first.'
    }
    $manifestPath = Join-Path $installerDir 'Cargo.toml'

    Step 'cargo test (installer crate, offline)' {
        & cargo test -j 2 --offline --manifest-path $manifestPath
        Assert ($LASTEXITCODE -eq 0) "cargo test exit code $LASTEXITCODE"
    }

    $setupExe = $null
    Step 'cargo build installer binary (release, offline)' {
        & cargo build --release --offline -j 2 --manifest-path $manifestPath
        Assert ($LASTEXITCODE -eq 0) "cargo build exit code $LASTEXITCODE"
        $targetDir = $env:CARGO_TARGET_DIR
        if (-not $targetDir) { $targetDir = Join-Path $installerDir 'target' }
        $script:setupExe = Join-Path $targetDir 'release\onyx-rust-installer.exe'
        Assert (Test-Path -LiteralPath $script:setupExe -PathType Leaf) "built binary missing: $script:setupExe"
    }
    $setupExe = $script:setupExe

    Step 'plain binary: dry-run ok, execute/self-test/system-level refused' {
        Assert ($null -ne $setupExe) 'setup binary not built (previous step failed)'
        $r = Invoke-Native $setupExe @('--dry-run')
        Assert ($r.ExitCode -eq 0) "--dry-run exit code $($r.ExitCode)"
        Assert ($r.Output -match 'per-user') 'dry-run plan must state per-user'
        $r = Invoke-Native $setupExe @('--execute')
        Assert ($r.ExitCode -eq 2) "--execute without payload exit code $($r.ExitCode), expected 2"
        Assert ($r.Output -match 'no payload embedded') '--execute refusal must name the missing payload'
        $r = Invoke-Native $setupExe @('--self-test')
        Assert ($r.ExitCode -eq 2) "--self-test without payload exit code $($r.ExitCode), expected 2"
        Assert ($r.Output -match 'SELF-TEST FAIL') '--self-test failure must be explicit'
        $r = Invoke-Native $setupExe @('--system-level', '--silent')
        Assert ($r.ExitCode -eq 2) "--system-level exit code $($r.ExitCode), expected 2"
        $r = Invoke-Native $setupExe @('--bogus')
        Assert ($r.ExitCode -eq 2) "unknown-arg exit code $($r.ExitCode), expected 2"
        $r = Invoke-Native $setupExe @('--dry-run', '--silent', '--wait-for-onyx-exit', '--launch-after-update')
        Assert ($r.ExitCode -eq 0) "self-update flags must parse (--dry-run exit $($r.ExitCode)): $($r.Output)"
    }

    $buildScript = Join-Path $PSScriptRoot 'build-windows.ps1'
    Step 'build-windows refuses missing/fake browser binary and bad version' {
        $emptyDir = Join-Path $tempRoot 'empty-browser'
        New-Item -ItemType Directory -Force -Path $emptyDir | Out-Null
        $outDir = Join-Path $tempRoot 'out-refused'
        Invoke-ExpectThrow {
            & $buildScript -BrowserBuildDir $emptyDir -Version $testVersion -OutputDir $outDir
        } 'REFUSED: browser executable not found' 'build without browser binary'
        Assert (-not (Test-Path -LiteralPath $outDir)) 'refused build still created output'
        Invoke-ExpectThrow {
            & $buildScript -BrowserBuildDir $emptyDir -Version '1.2' -OutputDir $outDir
        } 'REFUSED: Version' 'build with bad version'
        $fakeDir = Join-Path $tempRoot 'fake-browser'
        New-Item -ItemType Directory -Force -Path $fakeDir | Out-Null
        Set-Content -LiteralPath (Join-Path $fakeDir 'onyx-rust.exe') -Value 'not a pe'
        Invoke-ExpectThrow {
            & $buildScript -BrowserBuildDir $fakeDir -Version $testVersion -OutputDir $outDir
        } 'not a Windows PE' 'build with fake browser binary'
    }

    $browserDir = $BrowserBuildDir
    $usingPlaceholder = $false
    if (-not $browserDir) {
        Assert ($null -ne $setupExe) 'setup binary not built; cannot make placeholder PE'
        $browserDir = Join-Path $tempRoot 'placeholder-browser'
        New-Item -ItemType Directory -Force -Path $browserDir | Out-Null
        Copy-Item -LiteralPath $setupExe -Destination (Join-Path $browserDir 'onyx-rust.exe')
        $usingPlaceholder = $true
        Write-Host 'NOTE: using built installer binary as placeholder PE (packaging/install mechanics only, not the browser).'
    }
    $browserExe = Join-Path $browserDir 'onyx-rust.exe'
    # CEF sandbox model: UI lives in onyx-rust.dll next to the
    # bootstrap exe; check the DLL when the CEF runtime is present.
    $uiBinary = $browserExe
    $hostDll = Join-Path $browserDir 'onyx-rust.dll'
    if ((Test-Path -LiteralPath $hostDll -PathType Leaf) -and
        (Test-Path -LiteralPath (Join-Path $browserDir 'libcef.dll') -PathType Leaf)) {
        $uiBinary = $hostDll
    }
    $uiText = [System.Text.Encoding]::UTF8.GetString([System.IO.File]::ReadAllBytes($uiBinary))
    $uiPresent = $uiText.Contains('--gold:#f5c23d') -and $uiText.Contains('class="tabbar"') -and
        -not $uiText.Contains('Core slice 1 shell — Chromium engine not wired yet')
    # Waiver only when the UI is really absent: a package with the UI
    # must never be stamped waived/doNotShip.
    $waiveChromeUi = (-not $uiPresent) -and ($usingPlaceholder -or $AllowMissingChromeUi)
    Write-Host "  chrome UI present in ${uiBinary}: $uiPresent (waive=$waiveChromeUi)"

    Step 'build-windows refuses browser exe without Abdullah chrome UI (no waiver)' {
        if ($uiPresent) {
            Write-Host '  browser binary embeds chrome UI markers; refusal case not applicable'
        } else {
            Invoke-ExpectThrow {
                & $buildScript -BrowserBuildDir $browserDir -Version $testVersion `
                    -OutputDir (Join-Path $tempRoot 'out-noui') -WhatIf
            } 'does not embed' 'build without chrome UI and without waiver'
        }
    }

    Step 'build-windows -WhatIf validates and writes nothing' {
        $outDir = Join-Path $tempRoot 'out-whatif'
        & $buildScript -BrowserBuildDir $browserDir -Version $testVersion -OutputDir $outDir -AllowMissingChromeUi:$waiveChromeUi -WhatIf | Out-Null
        Assert (-not (Test-Path -LiteralPath $outDir)) 'WhatIf build created output'
    }

    Step 'install/uninstall scripts -WhatIf change nothing' {
        & (Join-Path $PSScriptRoot 'install-onyx-rust.ps1') `
            -ExePath $browserExe -Version $testVersion -WhatIf | Out-Null
        & (Join-Path $PSScriptRoot 'uninstall-onyx-rust.ps1') -WhatIf | Out-Null
        Assert ((Test-Path -LiteralPath $onyxRoot) -eq $onyxRootExistedBefore) `
            'WhatIf install/uninstall changed ONYX RUST root existence'
        Invoke-ExpectThrow {
            & (Join-Path $PSScriptRoot 'install-onyx-rust.ps1') `
                -ExePath (Join-Path $tempRoot 'nope.exe') -Version $testVersion -WhatIf
        } '.' 'install -WhatIf with missing exe'
        Invoke-ExpectThrow {
            & (Join-Path $PSScriptRoot 'install-onyx-rust.ps1') `
                -ExePath $browserExe -Version '..\..\evil' -WhatIf
        } '.' 'install -WhatIf with traversal version'
    }

    $builtSetup = $null
    if ($PackageSmoke -or $RealInstall) {
        Step 'package: single-file OnyxRustSetup.exe + zip + manifest + icon' {
            if ($usingPlaceholder) {
                Write-Host 'WARNING: placeholder PE package - proves packaging only, NOT a browser installer. Do not ship.'
            }
            $outDir = Join-Path $tempRoot 'out-package'
            $result = & $buildScript -BrowserBuildDir $browserDir -Version $testVersion -OutputDir $outDir -AllowMissingChromeUi:$waiveChromeUi
            $staging = Join-Path $outDir "OnyxRust-$testVersion-stable"
            $script:builtSetup = Join-Path $staging 'OnyxRustSetup.exe'
            Assert (Test-Path -LiteralPath $script:builtSetup -PathType Leaf) 'staging OnyxRustSetup.exe missing'
            Assert (Test-Path -LiteralPath "$staging.zip" -PathType Leaf) 'package zip missing'
            $manifest = Get-Content -LiteralPath (Join-Path $staging 'payload-manifest.json') -Raw | ConvertFrom-Json
            Assert ($manifest.version -eq $testVersion) 'manifest version mismatch'
            Assert ($manifest.signed -eq $false) 'manifest must state signed=false'
            Assert ($manifest.scope -match 'per-user') 'manifest must state per-user scope'
            Assert ($manifest.installPath -match '^C:') 'manifest must state the default C install path'
            Assert ($manifest.chromeUiGate -in @('pass', 'waived')) 'manifest chromeUiGate missing/invalid'
            if ($manifest.chromeUiGate -eq 'waived') {
                Assert ($manifest.doNotShip -eq $true) 'waived chrome UI package must be doNotShip=true'
                Write-Host '  WARNING: chromeUiGate=waived, doNotShip=true (evidence only; CI gate must fail)'
            }
            foreach ($entry in $manifest.files) {
                $actual = (Get-FileHash -LiteralPath (Join-Path $staging $entry.name) -Algorithm SHA256).Hash.ToLower()
                Assert ($actual -eq $entry.sha256) "manifest hash mismatch for $($entry.name)"
            }
            Assert ($result.ZipSha256 -match '^[0-9a-f]{64}$') 'zip sha256 not reported'
            $r = Invoke-Native $script:builtSetup @('--self-test')
            Assert ($r.ExitCode -eq 0) "OnyxRustSetup --self-test exit $($r.ExitCode): $($r.Output)"
            Assert ($r.Output -match 'SELF-TEST PASS') 'self-test PASS line missing'
            $r = Invoke-Native $script:builtSetup @('--inspect')
            Assert ($r.ExitCode -eq 0) "OnyxRustSetup --inspect exit $($r.ExitCode)"
            Assert ($r.Output -match 'onyx-rust\.exe') 'inspect must list the browser exe'
            # Embedded approved icon + version info in the setup file.
            Add-Type -AssemblyName System.Drawing
            $assoc = [System.Drawing.Icon]::ExtractAssociatedIcon($script:builtSetup)
            Assert ($null -ne $assoc) 'OnyxRustSetup.exe has no embedded icon'
            $vi = [System.Diagnostics.FileVersionInfo]::GetVersionInfo($script:builtSetup)
            Assert ($vi.ProductName -eq 'ONYX RUST') "version info ProductName is '$($vi.ProductName)'"
            Write-Host "  setup icon $($assoc.Width)x$($assoc.Height), ProductName=$($vi.ProductName), FileVersion=$($vi.FileVersion)"
        }
        $builtSetup = $script:builtSetup
    }

    if ($RealInstall) {
        Step 'real install + run + clean uninstall (per-user, sentinels)' {
            Assert ($null -ne $builtSetup) 'package step did not produce OnyxRustSetup.exe'
            $appDir = Join-Path $onyxRoot 'Application'
            Assert (-not (Test-Path -LiteralPath $appDir)) `
                "ONYX RUST already installed at $appDir; refusing to clobber it in a test"

            # Foreign-browser sentinels: create only if absent, never
            # write into a real Brave/Chrome profile.
            $sentinels = @()
            foreach ($rel in @('BraveSoftware\Brave-Browser\Application', 'Google\Chrome\Application')) {
                $dir = Join-Path $env:LOCALAPPDATA $rel
                $created = $false
                $file = Join-Path $dir 'onyx-installer-sentinel.txt'
                if (-not (Test-Path -LiteralPath $dir)) {
                    New-Item -ItemType Directory -Force -Path $dir | Out-Null
                    Set-Content -LiteralPath $file -Value 'do not touch'
                    $created = $true
                }
                $sentinels += [pscustomobject]@{ Dir = $dir; File = $file; Created = $created }
            }
            # Pre-existing user data must survive install + uninstall.
            $userData = Join-Path $onyxRoot 'User Data'
            New-Item -ItemType Directory -Force -Path $userData | Out-Null
            $dataSentinel = Join-Path $userData 'onyx-installer-sentinel.txt'
            Set-Content -LiteralPath $dataSentinel -Value 'keep me'

            try {
                $r = Invoke-Native $builtSetup @('--silent')
                Assert ($r.ExitCode -eq 0) "install exit $($r.ExitCode): $($r.Output)"
                $script:realInstallDone = $true
                Write-Host $r.Output

                $installedExe = Join-Path $appDir 'onyx-rust.exe'
                Assert ($installedExe -match '^C:[\\]Users[\\][^\\]+[\\]AppData[\\]Local[\\]ONYX[\\]ONYX-RUST[\\]Application[\\]onyx-rust\.exe$') `
                    "installed exe not at confirmed default path on C: $installedExe"
                Assert (Test-Path -LiteralPath $installedExe -PathType Leaf) 'installed onyx-rust.exe missing'
                $srcHash = (Get-FileHash -LiteralPath $browserExe -Algorithm SHA256).Hash
                $dstHash = (Get-FileHash -LiteralPath $installedExe -Algorithm SHA256).Hash
                Assert ($srcHash -eq $dstHash) 'installed browser exe differs from payload'
                $installedIcon = Join-Path $appDir 'onyx-rust-icon.ico'
                Assert ((Get-FileHash -LiteralPath $installedIcon -Algorithm SHA256).Hash.ToLower() -eq `
                    '83d438a861c0f85a8c638c5a458a82a6a285f0ecd94d81e0a277e165166a2751') 'installed icon is not the approved icon'
                $installedSetup = Join-Path $appDir "$testVersion\setup.exe"
                Assert (Test-Path -LiteralPath $installedSetup -PathType Leaf) 'installed setup.exe missing'
                Assert (Test-Path -LiteralPath (Join-Path $appDir "$testVersion\payload-manifest.json")) 'installed payload-manifest.json missing'
                Assert (Test-Path -LiteralPath $dataSentinel) 'installer touched pre-existing User Data'
                # Self-update state: version.txt + update-state.json.
                # First install over no Application: no previous
                # version and no rollback copy.
                $versionTxt = (Get-Content -LiteralPath (Join-Path $appDir 'version.txt') -Raw).Trim()
                Assert ($versionTxt -eq $testVersion) "Application\version.txt is '$versionTxt', expected '$testVersion'"
                $updateState = Get-Content -LiteralPath (Join-Path $appDir 'update-state.json') -Raw | ConvertFrom-Json
                Assert ($updateState.version -eq $testVersion) 'update-state.json version mismatch'
                Assert ($null -eq $updateState.previous_version) 'first install must record previous_version=null'
                Assert ($null -eq $updateState.rollback_dir) 'first install must record rollback_dir=null'
                Assert (-not (Test-Path -LiteralPath (Join-Path $appDir 'rollback'))) 'first install must not create a rollback copy'

                # Shortcuts: exist, target the installed exe, approved icon.
                $desktop = [Environment]::GetFolderPath('Desktop')
                $links = @(
                    (Join-Path $desktop 'ONYX RUST.lnk'),
                    (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\ONYX RUST.lnk'))
                $shell = New-Object -ComObject WScript.Shell
                foreach ($linkPath in $links) {
                    Assert (Test-Path -LiteralPath $linkPath -PathType Leaf) "shortcut missing: $linkPath"
                    $lnk = $shell.CreateShortcut($linkPath)
                    Assert ($lnk.TargetPath -eq $installedExe) "shortcut target '$($lnk.TargetPath)' != '$installedExe'"
                    Assert ($lnk.IconLocation -like "$installedIcon*") "shortcut icon '$($lnk.IconLocation)' is not the approved icon"
                }

                # Registry uninstall entry.
                $unKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\ONYX RUST'
                Assert (Test-Path $unKey) 'uninstall registry entry missing'
                $props = Get-ItemProperty $unKey
                Assert ($props.DisplayName -eq 'ONYX RUST') 'DisplayName mismatch'
                Assert ($props.DisplayVersion -eq $testVersion) 'DisplayVersion mismatch'
                Assert ($props.InstallLocation -eq $onyxRoot) "InstallLocation '$($props.InstallLocation)' != default C root '$onyxRoot'" 
                Assert ($props.UninstallString -like "*$installedSetup*--uninstall*") 'UninstallString mismatch'
                Assert ($props.QuietUninstallString -like '*--silent*') 'QuietUninstallString mismatch'

                if (-not $usingPlaceholder) {
                    $r = Invoke-Native $installedExe @('--version')
                    Assert ($r.ExitCode -eq 0) "installed browser --version exit $($r.ExitCode): $($r.Output)"
                    Assert ($r.Output -match 'ONYX RUST') "installed browser --version output: $($r.Output)"
                    Write-Host "  installed browser: $($r.Output.Trim())"
                    # GUI launch attempt: recorded, not gated (headless
                    # runner GPU/display can legitimately refuse).
                    $proc = Start-Process -FilePath $installedExe -PassThru
                    Start-Sleep -Seconds 5
                    if (-not $proc.HasExited) {
                        Write-Host '  GUI launch: process alive after 5s, killing its tree'
                        & taskkill /PID $proc.Id /T /F | Out-Null
                        Start-Sleep -Seconds 2
                    } else {
                        Write-Host "  GUI launch: exited early with code $($proc.ExitCode) (recorded, not gated)"
                    }
                } else {
                    Write-Host '  NOTE: placeholder browser, --version/GUI launch skipped (not the browser).'
                }

                $installedWinHost = Join-Path $appDir 'onyx-rust-win-host.exe'
                if (Test-Path -LiteralPath $installedWinHost -PathType Leaf) {
                    $r = Invoke-Native $installedWinHost @('--self-test')
                    Write-Host $r.Output
                    Assert ($r.ExitCode -eq 0) "installed win-host --self-test exit $($r.ExitCode)"
                } else {
                    Write-Host '  NOTE: win-host not in payload, installed self-test skipped.'
                }

                # No installed-browser process may lock files now.
                Get-Process -Name 'onyx-rust' -ErrorAction SilentlyContinue |
                    Where-Object { $_.Path -eq $installedExe } |
                    ForEach-Object { & taskkill /PID $_.Id /T /F | Out-Null }
                Start-Sleep -Seconds 1

                # Reinstall over the live install (the self-update
                # shape, same version): --wait-for-onyx-exit must
                # pass with no browser running, a rollback copy of
                # the previous install must appear, update-state
                # must record previous_version, User Data intact.
                $r = Invoke-Native $builtSetup @('--silent', '--wait-for-onyx-exit')
                Assert ($r.ExitCode -eq 0) "reinstall-over-existing exit $($r.ExitCode): $($r.Output)"
                Write-Host $r.Output
                $versionTxt = (Get-Content -LiteralPath (Join-Path $appDir 'version.txt') -Raw).Trim()
                Assert ($versionTxt -eq $testVersion) "version.txt after reinstall is '$versionTxt'"
                $updateState = Get-Content -LiteralPath (Join-Path $appDir 'update-state.json') -Raw | ConvertFrom-Json
                Assert ($updateState.previous_version -eq $testVersion) "update-state previous_version is '$($updateState.previous_version)', expected '$testVersion'"
                Assert ($updateState.rollback_dir -eq "rollback/$testVersion") "update-state rollback_dir is '$($updateState.rollback_dir)'"
                $rollbackExe = Join-Path $appDir "rollback\$testVersion\onyx-rust.exe"
                Assert (Test-Path -LiteralPath $rollbackExe -PathType Leaf) 'rollback copy of previous browser exe missing'
                Assert ((Get-FileHash -LiteralPath $rollbackExe -Algorithm SHA256).Hash -eq $srcHash) 'rollback browser exe differs from the previous install'
                Assert (Test-Path -LiteralPath (Join-Path $appDir 'rollback\rollback-manifest.json')) 'rollback-manifest.json missing'
                Assert (Test-Path -LiteralPath $dataSentinel) 'reinstall-over-existing touched User Data'

                # Uninstall preserving user data.
                $r = Invoke-Native $installedSetup @('--uninstall', '--silent')
                Assert ($r.ExitCode -eq 0) "uninstall exit $($r.ExitCode): $($r.Output)"
                Assert (Wait-Gone $appDir 60) 'Application still present 60s after uninstall'
                foreach ($linkPath in $links) {
                    Assert (-not (Test-Path -LiteralPath $linkPath)) "shortcut survived uninstall: $linkPath"
                }
                Assert (-not (Test-Path $unKey)) 'registry entry survived uninstall'
                Assert (Test-Path -LiteralPath $dataSentinel) 'uninstall deleted preserved User Data'
                foreach ($s in $sentinels) {
                    Assert (Test-Path -LiteralPath $s.Dir) "foreign browser dir vanished: $($s.Dir)"
                    if ($s.Created) {
                        Assert ((Get-Content -LiteralPath $s.File -Raw) -match 'do not touch') "foreign sentinel modified: $($s.File)"
                    }
                }

                # Reinstall, then uninstall deleting the profile.
                $r = Invoke-Native $builtSetup @('--silent')
                Assert ($r.ExitCode -eq 0) "reinstall exit $($r.ExitCode): $($r.Output)"
                Assert (Test-Path -LiteralPath $installedExe) 'reinstall did not restore the browser exe'
                $versionTxt = (Get-Content -LiteralPath (Join-Path $appDir 'version.txt') -Raw).Trim()
                Assert ($versionTxt -eq $testVersion) "version.txt after reinstall-after-uninstall is '$versionTxt'"
                $updateState = Get-Content -LiteralPath (Join-Path $appDir 'update-state.json') -Raw | ConvertFrom-Json
                Assert ($null -eq $updateState.previous_version) 'reinstall after uninstall is a first install: previous_version must be null'
                $r = Invoke-Native $installedSetup @('--uninstall', '--silent', '--delete-profile')
                Assert ($r.ExitCode -eq 0) "delete-profile uninstall exit $($r.ExitCode): $($r.Output)"
                Assert (Wait-Gone $onyxRoot 60) 'ONYX RUST root still present 60s after --delete-profile uninstall'
                $script:realInstallDone = $false
                foreach ($s in $sentinels) {
                    Assert (Test-Path -LiteralPath $s.Dir) "foreign browser dir vanished: $($s.Dir)"
                }
            } finally {
                foreach ($s in $sentinels) {
                    if ($s.Created -and (Test-Path -LiteralPath $s.File)) {
                        Remove-Item -LiteralPath $s.File -Force -ErrorAction SilentlyContinue
                        # Remove only the empty dirs we created, leaf-up.
                        $d = $s.Dir
                        while ($d -and $d.StartsWith($env:LOCALAPPDATA) -and
                               -not (Get-ChildItem -LiteralPath $d -Force -ErrorAction SilentlyContinue)) {
                            Remove-Item -LiteralPath $d -Force -ErrorAction SilentlyContinue
                            $d = Split-Path -Parent $d
                        }
                    }
                }
            }
        }
    }
} finally {
    if ($script:realInstallDone) {
        # Best-effort cleanup so a failed test does not leave an install.
        $installedSetup = Join-Path $onyxRoot "Application\$testVersion\setup.exe"
        if (Test-Path -LiteralPath $installedSetup) {
            Write-Host 'cleanup: uninstalling the test install (--delete-profile)'
            & $installedSetup --uninstall --silent --delete-profile | Out-Host
            [void](Wait-Gone $onyxRoot 60)
        }
    }
    if (Test-Path -LiteralPath $tempRoot) {
        Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
}

if ($script:failures -gt 0) {
    Write-Host "FAILED: $script:failures step(s) failed."
    exit 1
}
Write-Host 'ALL CHECKS PASSED.'
exit 0
