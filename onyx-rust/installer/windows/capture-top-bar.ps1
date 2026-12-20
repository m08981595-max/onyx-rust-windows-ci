# ONYX RUST - Windows top-bar screenshot evidence (CI / device).
#
# Launches the INSTALLED browser (default path on C only), waits for
# its main window, brings it to the foreground, captures the full
# window plus a top-strip crop (scaled chrome height is 137px in
# stage7_host.cc; crop 170px to include its lower edge), writes a
# JSON report with pixel statistics, then kills the process tree.
#
# Fails (exit 1) when: exe missing or not under the confirmed default
# C path, process exits early, no main window appears, the window is
# degenerate, or the top strip is blank/flat (too few distinct sampled
# colours) - a black/empty screenshot must never pass as evidence.
# Gold/cream pixel ratios are reported, not gated: the wrong-UI shell
# is caught by ci/check_chrome_ui_gate.py, this script proves what the
# installed window actually looks like on Windows.
#
#   pwsh -NoProfile -File installer/windows/capture-top-bar.ps1 `
#     -ExePath "$env:LOCALAPPDATA\ONYX\ONYX-RUST\Application\onyx-rust.exe" `
#     -OutputDir artifact-staging-screenshot
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$ExePath,
    [Parameter(Mandatory = $true)][string]$OutputDir,
    [int]$WaitSeconds = 30,
    [int]$SettleSeconds = 5,
    [int]$TopCropHeight = 170,
    [string]$BrowserArgs = '',
    [switch]$AllowSmallWindow
)
$ErrorActionPreference = 'Stop'
if (-not $BrowserArgs -and $env:ONYX_BROWSER_ARGS) { $BrowserArgs = $env:ONYX_BROWSER_ARGS }

$exeFull = [System.IO.Path]::GetFullPath($ExePath)
if ($exeFull -notmatch '^C:[\\]Users[\\][^\\]+[\\]AppData[\\]Local[\\]ONYX[\\]ONYX-RUST[\\]Application[\\]onyx-rust\.exe$') {
    throw "REFUSED: screenshot target is not the installed exe at the confirmed default path on C: $exeFull"
}
if (-not (Test-Path -LiteralPath $exeFull -PathType Leaf)) {
    throw "REFUSED: installed browser exe missing: $exeFull"
}
New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
$outFull = [System.IO.Path]::GetFullPath($OutputDir)

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class OnyxWin32 {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
}
'@

$proc = $null
try {
    $proc = Start-Process -FilePath $exeFull -WorkingDirectory (Split-Path -Parent $exeFull) -PassThru -ArgumentList ($BrowserArgs -split '\s+' | Where-Object { $_ }) `
        -RedirectStandardOutput (Join-Path $outFull 'host-stdout.log') `
        -RedirectStandardError (Join-Path $outFull 'host-stderr.log')
    $deadline = (Get-Date).AddSeconds($WaitSeconds)
    $handle = [IntPtr]::Zero
    while ((Get-Date) -lt $deadline) {
        if ($proc.HasExited) {
            throw "installed browser exited early (code $($proc.ExitCode)) before a window appeared"
        }
        $proc.Refresh()
        if ($proc.MainWindowHandle -ne [IntPtr]::Zero -and
            [OnyxWin32]::IsWindowVisible($proc.MainWindowHandle)) {
            $handle = $proc.MainWindowHandle
            break
        }
        Start-Sleep -Milliseconds 500
    }
    if ($handle -eq [IntPtr]::Zero) {
        throw "no visible main window within ${WaitSeconds}s (pid $($proc.Id))"
    }
    [void][OnyxWin32]::ShowWindow($handle, 9)  # SW_RESTORE
    [void][OnyxWin32]::SetForegroundWindow($handle)
    Start-Sleep -Seconds $SettleSeconds
    if ($proc.HasExited) {
        throw "installed browser exited during settle (code $($proc.ExitCode))"
    }
    $proc.Refresh()
    $title = $proc.MainWindowTitle
    $rect = [OnyxWin32+RECT]::new()
    if (-not [OnyxWin32]::GetWindowRect($handle, [ref]$rect)) {
        throw 'GetWindowRect failed for the main window'
    }
    $width = $rect.Right - $rect.Left
    $height = $rect.Bottom - $rect.Top
    if (-not $AllowSmallWindow -and ($width -lt 400 -or $height -lt 300)) {
        throw "main window degenerate: ${width}x${height} at ($($rect.Left),$($rect.Top))"
    }

    # CEF first paint can lag window creation (black window on
    # runner 50583167602): retry capture until the chrome UI is
    # really painted (colours + gold/cream pixels + non-trivial
    # PNG), up to 60s; the last capture is kept either way.
    $fullPath = Join-Path $outFull 'onyx-rust-window.png'
    $topPath = Join-Path $outFull 'onyx-rust-top-bar.png'
    $colours = @{}; $sampled = 0; $goldish = 0; $dark = 0; $cropHeight = 0
    $paintDeadline = (Get-Date).AddSeconds(60)
    while ($true) {
        $proc.Refresh()
        $title = $proc.MainWindowTitle
        $rect = [OnyxWin32+RECT]::new()
        if (-not [OnyxWin32]::GetWindowRect($handle, [ref]$rect)) {
            throw 'GetWindowRect failed for the main window'
        }
        $width = $rect.Right - $rect.Left
        $height = $rect.Bottom - $rect.Top
        if (-not $AllowSmallWindow -and ($width -lt 400 -or $height -lt 300)) {
            throw "main window degenerate: ${width}x${height} at ($($rect.Left),$($rect.Top))"
        }
        $full = New-Object System.Drawing.Bitmap($width, $height)
        $gfx = [System.Drawing.Graphics]::FromImage($full)
        try {
            $gfx.CopyFromScreen($rect.Left, $rect.Top, 0, 0,
                (New-Object System.Drawing.Size($width, $height)))
        } finally { $gfx.Dispose() }
        $full.Save($fullPath, [System.Drawing.Imaging.ImageFormat]::Png)

        $cropHeight = [Math]::Min($TopCropHeight, $height)
        $crop = $full.Clone(
            (New-Object System.Drawing.Rectangle(0, 0, $width, $cropHeight)),
            $full.PixelFormat)
        $crop.Save($topPath, [System.Drawing.Imaging.ImageFormat]::Png)

        # Pixel statistics on the top strip, sampled every 4px.
        $colours = @{}
        $sampled = 0; $goldish = 0; $dark = 0
        for ($y = 0; $y -lt $cropHeight; $y += 4) {
            for ($x = 0; $x -lt $width; $x += 4) {
                $c = $crop.GetPixel($x, $y)
                $colours["$($c.R),$($c.G),$($c.B)"] = $true
                $sampled++
                # Abdullah UI gold/cream family: warm, red >= green >= blue.
                if ($c.R -gt 140 -and $c.G -gt 90 -and $c.R -ge $c.G -and $c.G -ge $c.B -and ($c.R - $c.B) -gt 40) { $goldish++ }
                if ($c.R -lt 60 -and $c.G -lt 60 -and $c.B -lt 60) { $dark++ }
            }
        }
        $crop.Dispose(); $full.Dispose()
        $painted = ($colours.Count -ge 8) -and ($sampled -gt 0) -and
            (($goldish / $sampled) -gt 0.003) -and
            ((Get-Item -LiteralPath $topPath).Length -ge 2048)
        Write-Host "capture attempt: colours=$($colours.Count) goldish=$goldish/$sampled topPng=$((Get-Item -LiteralPath $topPath).Length) painted=$painted"
        if ($AllowSmallWindow -or $painted -or (Get-Date) -ge $paintDeadline) { break }
        if ($proc.HasExited) { throw "installed browser exited during capture (code $($proc.ExitCode))" }
        Start-Sleep -Seconds 3
    }

    $report = [ordered]@{
        exe            = $exeFull
        pid            = $proc.Id
        windowTitle    = $title
        windowRect     = [ordered]@{ left = $rect.Left; top = $rect.Top; width = $width; height = $height }
        fullScreenshot = 'onyx-rust-window.png'
        topBarCrop     = 'onyx-rust-top-bar.png'
        topCropHeight  = $cropHeight
        sampledPixels  = $sampled
        distinctColours = $colours.Count
        goldishRatio   = [Math]::Round($goldish / $sampled, 4)
        darkRatio      = [Math]::Round($dark / $sampled, 4)
        capturedUtc    = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
    }
    $reportJson = $report | ConvertTo-Json -Depth 4
    [System.IO.File]::WriteAllText(
        (Join-Path $outFull 'top-bar-report.json'), $reportJson,
        (New-Object System.Text.UTF8Encoding($false)))
    Write-Host $reportJson

    if (-not $AllowSmallWindow -and $colours.Count -lt 8) {
        throw "top-bar crop is blank/flat: only $($colours.Count) distinct sampled colours"
    }
    if (-not $AllowSmallWindow -and ($goldish / $sampled) -le 0.003) {
        foreach ($log in @('host-stdout.log', 'host-stderr.log')) {
            $logPath = Join-Path $outFull $log
            if (Test-Path -LiteralPath $logPath) {
                Write-Host "--- $log (tail) ---"
                Get-Content -LiteralPath $logPath -Tail 40 | Write-Host
            }
        }
        throw "top-bar crop has no Abdullah UI gold/cream pixels (goldish $goldish/$sampled, dark $($report.darkRatio)): chrome UI did not paint"
    }
    foreach ($png in @($fullPath, $topPath)) {
        if ((Get-Item -LiteralPath $png).Length -lt 2048) {
            throw "screenshot suspiciously small: $png ($((Get-Item -LiteralPath $png).Length) bytes)"
        }
    }
    Write-Host "TOP-BAR SCREENSHOT PASS: $topPath (${width}x${cropHeight}, $($colours.Count) colours, goldish $($report.goldishRatio))"
} finally {
    if ($proc -and -not $proc.HasExited) {
        & taskkill /PID $proc.Id /T /F | Out-Null
        Start-Sleep -Seconds 2
    }
    # CEF/child processes of the installed exe must not survive.
    Get-Process -Name 'onyx-rust' -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -eq $exeFull } |
        ForEach-Object { & taskkill /PID $_.Id /T /F | Out-Null }
}
