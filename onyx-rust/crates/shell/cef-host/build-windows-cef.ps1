# ONYX RUST - build the real CEF host for Windows (GitHub Windows first).
#
# Same stage7_host.cc + Abdullah's chrome_ui_html.h literally, on
# official CEF Windows 158.0.7 (same version as the Linux proof).
# Sandbox model (CEF >= M138): the host is built as onyx-rust.dll
# exporting RunWinMain; onyx-rust.exe in the package is CEF's
# official bootstrap.exe renamed, which loads onyx-rust.dll and
# passes sandbox_info. No no_sandbox in distribution.
#
# Output dir (-OutputDir) is a complete runnable/installable payload:
#   onyx-rust.exe (bootstrap) + onyx-rust.dll (host+UI) + libcef.dll
#   + chrome_elf.dll + *.pak + icudtl.dat + locales/*.pak + ...
# Feed it to installer/windows/build-windows.ps1 -BrowserBuildDir.
# This script never installs and never touches a user device.
[CmdletBinding()]
param(
    [string]$OutputDir = (Join-Path $PSScriptRoot 'out-windows-cef'),
    [string]$CefDir = '',
    [switch]$SkipCargo,
    # Native shell: Chromium UI as-is + Rust Shields (native_host.cc)
    # instead of the stage7 custom chrome. Same bootstrap/sandbox/
    # payload contract; bootstrap icon/version rebranded to ONYX RUST.
    [switch]$NativeShell,
    [string]$Version = '0.1.1.0'
)
$ErrorActionPreference = 'Stop'

$cefVersion = '158.0.7+g8900448+chromium-158.0.8127.108'
$cefUrl = 'https://cef-builds.spotifycdn.com/cef_binary_158.0.7%2Bg8900448%2Bchromium-158.0.8127.108_windows64_minimal.tar.bz2'
$cefSha256 = '023833365c59078555fc083642083dfdd047213bc91f2fbf54074089bfc3e9af'
$cefTarBytes = 181219954

$hostDir = $PSScriptRoot
$root = (Resolve-Path (Join-Path $hostDir '..\..\..')).Path
$work = Join-Path $env:RUNNER_TEMP 'onyx-cef-windows'
if (-not $env:RUNNER_TEMP) { $work = Join-Path $env:TEMP 'onyx-cef-windows' }
New-Item -ItemType Directory -Force -Path $work | Out-Null

function Invoke-Checked([string]$What, [scriptblock]$Body) {
    & $Body
    if ($LASTEXITCODE -ne 0) { throw "$What failed with exit code $LASTEXITCODE" }
}

# ---- Official CEF Windows distribution (pinned version + hash). ----
if (-not $CefDir) {
    $tar = Join-Path $work 'cef-win64-minimal.tar.bz2'
    if (-not (Test-Path $tar) -or (Get-Item $tar).Length -ne $cefTarBytes) {
        Write-Host "downloading official CEF $cefVersion windows64 minimal..."
        Invoke-WebRequest -Uri $cefUrl -OutFile $tar
    }
    $hash = (Get-FileHash $tar -Algorithm SHA256).Hash.ToLower()
    if ($hash -ne $cefSha256) { throw "CEF tarball sha256 mismatch: $hash" }
    $CefDir = Join-Path $work 'cef'
    if (-not (Test-Path (Join-Path $CefDir 'include\cef_version.h'))) {
        New-Item -ItemType Directory -Force -Path $CefDir | Out-Null
        Invoke-Checked 'extract CEF' { tar -xjf $tar --strip-components=1 -C $CefDir }
    }
}
$versionHeader = Get-Content (Join-Path $CefDir 'include\cef_version.h') -Raw
if ($versionHeader -notmatch [regex]::Escape($cefVersion)) {
    throw "CEF version mismatch in $CefDir (expected $cefVersion)"
}
Write-Host "CEF $cefVersion at $CefDir"

# ---- Rust shell staticlib (MSVC, same as the rest of Windows CI). ----
if (-not $SkipCargo) {
    Push-Location $root
    try {
        Invoke-Checked 'cargo build shell lib' {
            cargo build -p onyx-rust-shell --lib --release --locked
        }
    } finally { Pop-Location }
}
$rustLib = Join-Path $root 'target\release\onyx_rust_shell.lib'
if (-not (Test-Path $rustLib)) {
    $rustLib = Join-Path $root 'target\release\libonyx_rust_shell.a'
}
if (-not (Test-Path $rustLib)) { throw "rust shell staticlib not found under target\release" }
Write-Host "rust lib: $rustLib ($((Get-Item $rustLib).Length) bytes)"

# ---- libcef_dll_wrapper via CEF's own CMake (sandbox on). ----
$cefBuild = Join-Path $work 'cef-build'
Invoke-Checked 'cmake configure CEF' {
    cmake -S $CefDir -B $cefBuild -A x64 -DUSE_SANDBOX=ON -DCEF_RUNTIME_LIBRARY_FLAG=/MD
}
Invoke-Checked 'cmake build libcef_dll_wrapper' {
    cmake --build $cefBuild --config Release --target libcef_dll_wrapper --parallel
}
$wrapper = Get-ChildItem $cefBuild -Recurse -Filter 'libcef_dll_wrapper.lib' |
    Select-Object -First 1
if (-not $wrapper) { throw 'libcef_dll_wrapper.lib not produced' }
Write-Host "wrapper: $($wrapper.FullName) ($($wrapper.Length) bytes)"

# ---- Host DLL with MSVC (cl from the VS dev environment on the runner). ----
$cl = Get-Command cl.exe -ErrorAction SilentlyContinue
if (-not $cl) {
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    $vcvars = Join-Path $vsPath 'VC\Auxiliary\Build\vcvars64.bat'
    if (-not (Test-Path $vcvars)) { throw "vcvars64.bat not found: $vcvars" }
    cmd /c "`"$vcvars`" >nul 2>&1 && set" | ForEach-Object {
        if ($_ -match '^([^=]+)=(.*)$') { Set-Item "env:$($matches[1])" $matches[2] }
    }
    $cl = Get-Command cl.exe -ErrorAction SilentlyContinue
    if (-not $cl) { throw 'cl.exe still not on PATH after vcvars64' }
}
New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
$dll = Join-Path $OutputDir 'onyx-rust.dll'
# CEF_API_VERSION_LAST matches the wrapper built with USE_SANDBOX=ON
# and the bootstrap contract (see cef_variables.cmake).
if ($NativeShell) {
    Invoke-Checked 'cl native_host.cc -> onyx-rust.dll' {
        cl.exe /nologo /std:c++20 /O2 /MD /EHsc /utf-8 /bigobj /DNDEBUG /DWRAPPING_CEF_SHARED `
            /DCEF_API_VERSION=CEF_API_VERSION_LAST /DUNICODE /D_UNICODE `
            "/I$CefDir" "/I$hostDir" `
            (Join-Path $hostDir 'native_host.cc') `
            $wrapper.FullName `
            (Join-Path $CefDir 'Release\libcef.lib') `
            $rustLib `
            /link /DLL "/OUT:$dll" `
            user32.lib gdi32.lib shell32.lib advapi32.lib ws2_32.lib `
            bcrypt.lib crypt32.lib secur32.lib ncrypt.lib `
            ole32.lib oleaut32.lib uuid.lib winmm.lib version.lib `
            shlwapi.lib iphlpapi.lib psapi.lib dbghelp.lib setupapi.lib `
            cfgmgr32.lib powrprof.lib synchronization.lib ntdll.lib userenv.lib `
            comctl32.lib comdlg32.lib opengl32.lib imm32.lib propsys.lib
    }
} else {
Invoke-Checked 'cl stage7 units -> onyx-rust.dll' {
    # /utf-8: host source carries Arabic UTF-8 comments/strings;
    # MSVC's default codepage would mangle/reject them. /bigobj:
    # 18k-line host TU.
    cl.exe /nologo /std:c++20 /O2 /MD /EHsc /utf-8 /bigobj /DNDEBUG /DWRAPPING_CEF_SHARED `
        /DCEF_API_VERSION=CEF_API_VERSION_LAST /DUNICODE /D_UNICODE `
        "/I$CefDir" "/I$hostDir" `
        (Join-Path $hostDir 'stage7_host.cc') `
        (Join-Path $hostDir 'stage7_icon.cc') `
        (Join-Path $hostDir 'stage7_util.cc') `
        (Join-Path $hostDir 'stage7_pages.cc') `
        (Join-Path $hostDir 'stage7_popups.cc') `
        (Join-Path $hostDir 'stage7_fetch.cc') `
        (Join-Path $hostDir 'stage7_window.cc') `
        (Join-Path $hostDir 'stage7_tabs.cc') `
        (Join-Path $hostDir 'stage7_nav.cc') `
        (Join-Path $hostDir 'stage7_wallet.cc') `
        (Join-Path $hostDir 'stage7_chrome.cc') `
        (Join-Path $hostDir 'stage7_menus.cc') `
        (Join-Path $hostDir 'stage7_session.cc') `
        (Join-Path $hostDir 'stage7_client.cc') `
        (Join-Path $hostDir 'stage7_render.cc') `
        $wrapper.FullName `
        (Join-Path $CefDir 'Release\libcef.lib') `
        $rustLib `
        /link /DLL "/OUT:$dll" `
        user32.lib gdi32.lib shell32.lib advapi32.lib ws2_32.lib `
        bcrypt.lib crypt32.lib secur32.lib ncrypt.lib `
        ole32.lib oleaut32.lib uuid.lib winmm.lib version.lib `
        shlwapi.lib iphlpapi.lib psapi.lib dbghelp.lib setupapi.lib `
        cfgmgr32.lib powrprof.lib synchronization.lib ntdll.lib userenv.lib `
        comctl32.lib comdlg32.lib opengl32.lib imm32.lib propsys.lib
}
}
if (-not (Test-Path $dll)) { throw "host dll not produced: $dll" }
# Link byproducts are not runtime payload.
foreach ($junk in @('onyx-rust.exp', 'onyx-rust.lib')) {
    $junkPath = Join-Path $OutputDir $junk
    if (Test-Path $junkPath) { Remove-Item $junkPath -Force }
}

# ---- Assemble the complete payload next to the DLL. ----
Copy-Item (Join-Path $CefDir 'Release\bootstrap.exe') (Join-Path $OutputDir 'onyx-rust.exe') -Force
if ($NativeShell) {
    $assets = Join-Path $root 'assets'
    Copy-Item (Join-Path $assets 'onyx-rust-icon.ico') (Join-Path $OutputDir 'onyx-rust-icon.ico') -Force
    foreach ($size in @(16, 32, 64, 128, 256)) {
        Copy-Item (Join-Path $assets "onyx-rust-icon-$size.png") (Join-Path $OutputDir "onyx-rust-icon-$size.png") -Force
    }
    # Internal tab-policy extension + Rust Native Messaging host ship
    # inside the app directory (distribution channel): the host loads
    # internal-ext/ next to the exe, the installer writes the NM
    # manifest into the profile pointing at policy-native-host.exe.
    $extOut = Join-Path $OutputDir 'internal-ext'
    New-Item -ItemType Directory -Force -Path $extOut | Out-Null
    foreach ($name in @('manifest.json', 'sw.js', 'content.js')) {
        Copy-Item (Join-Path $hostDir "internal-ext\$name") (Join-Path $extOut $name) -Force
    }
    $policyHostExe = Join-Path $OutputDir 'policy-native-host.exe'
    Invoke-Checked 'rustc policy-native-host.exe' {
        rustc -O (Join-Path $hostDir 'restart-policy\policy_native_host.rs') -o $policyHostExe
    }
    if (-not (Test-Path $policyHostExe)) { throw "policy-native-host.exe not produced" }
    Write-Host "policy-native-host.exe $((Get-Item $policyHostExe).Length) bytes + internal-ext/"
    $brandScript = Join-Path $root 'installer\windows\brand-bootstrap.ps1'
    Invoke-Checked 'brand bootstrap icon/version' {
        & pwsh -NoProfile -File $brandScript -ExePath (Join-Path $OutputDir 'onyx-rust.exe') -IconPath (Join-Path $OutputDir 'onyx-rust-icon.ico') -Version $Version
    }
}
foreach ($name in @('chrome_elf.dll', 'd3dcompiler_47.dll', 'dxcompiler.dll',
                    'libcef.dll', 'v8_context_snapshot.bin',
                    'vk_swiftshader.dll', 'vk_swiftshader_icd.json',
                    'vulkan-1.dll')) {
    Copy-Item (Join-Path $CefDir "Release\$name") (Join-Path $OutputDir $name) -Force
}
foreach ($name in @('chrome_100_percent.pak', 'chrome_200_percent.pak',
                    'icudtl.dat', 'resources.pak')) {
    Copy-Item (Join-Path $CefDir "Resources\$name") (Join-Path $OutputDir $name) -Force
}
$localesOut = Join-Path $OutputDir 'locales'
New-Item -ItemType Directory -Force -Path $localesOut | Out-Null
Copy-Item (Join-Path $CefDir 'Resources\locales\*.pak') $localesOut -Force
Copy-Item (Join-Path $CefDir 'LICENSE.txt') (Join-Path $OutputDir 'CEF-LICENSE.txt') -Force

# Host identity markers must be inside the host DLL literally.
$dllText = [System.Text.Encoding]::UTF8.GetString([System.IO.File]::ReadAllBytes($dll))
$markers = if ($NativeShell) {
    @('NATIVE_SHELL', 'ONYX Shields', 'onyx://shields/', 'INTERNAL_EXT loaded-from-app-dir', 'SEED_PROFILE', 'silent-debugger-extension-api', 'ONYX_TUNE spare-off,comp-ext-off,net-inproc')
} else {
    @('<title>Onyx Rust – Browser Chrome</title>',
      '--cream:#efe4c4', '--gold:#f5c23d',
      'class="tabbar"', 'class="omnibox"')
}
foreach ($marker in $markers) {
    if (-not $dllText.Contains($marker)) {
        throw "host marker missing from onyx-rust.dll: $marker"
    }
}
$files = Get-ChildItem $OutputDir -Recurse -File
$total = ($files | Measure-Object Length -Sum).Sum
Write-Host "ONYX RUST Windows CEF payload built (not installed, not published):"
Write-Host "  dir   : $OutputDir"
Write-Host "  files : $($files.Count)"
Write-Host "  bytes : $total"
Write-Host "  dll   : $dll ($((Get-Item $dll).Length) bytes)"
Write-Host "  exe   : onyx-rust.exe = CEF bootstrap (sandbox), loads onyx-rust.dll"
[pscustomobject]@{
    OutputDir  = $OutputDir
    Files      = $files.Count
    TotalBytes = $total
    DllBytes   = (Get-Item $dll).Length
    CefVersion = $cefVersion
}
