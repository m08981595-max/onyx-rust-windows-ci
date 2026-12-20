# ONYX RUST — تثبيت لكل مستخدم (مساعد تطوير/CI؛ المثبّت الرسمي
# ملف واحد OnyxRustSetup.exe من build-windows.ps1، وهذا السكربت
# يطابق نفس المسارات/الهوية لفحوص WhatIf والتطوير).
# بلا صلاحيات مدير، دون لمس Brave/Chrome، ودون نقل بيانات.
# الاستعمال: powershell -ExecutionPolicy Bypass -File install-onyx-rust.ps1 -ExePath .\onyx-rust.exe -Version 0.1.0.0 [-WhatIf]
[CmdletBinding(SupportsShouldProcess = $true)]
param(
  [Parameter(Mandatory = $true)][string]$ExePath,
  [Parameter(Mandatory = $true)][string]$Version,
  [string]$IconPath = (Join-Path $PSScriptRoot 'onyx-rust-icon.ico')
)
$ErrorActionPreference = 'Stop'

if ($Version -notmatch '^\d+\.\d+\.\d+\.\d+$') {
  throw "إصدار غير صالح (أربعة أجزاء رقمية فقط): $Version"
}
if (-not (Test-Path -LiteralPath $ExePath -PathType Leaf)) {
  throw "onyx-rust.exe غير موجود: $ExePath"
}
$exeItem = Get-Item -LiteralPath $ExePath
$stream = [System.IO.File]::OpenRead($exeItem.FullName)
try { $b0 = $stream.ReadByte(); $b1 = $stream.ReadByte() } finally { $stream.Dispose() }
if ($exeItem.Length -lt 2 -or $b0 -ne 0x4D -or $b1 -ne 0x5A) {
  throw "الملف الممرَّر ليس ثنائي ويندوز حقيقيًا (لا ترويسة MZ): $ExePath"
}
if (-not (Test-Path -LiteralPath $IconPath -PathType Leaf)) {
  throw "الأيقونة المعتمدة غير موجودة: $IconPath"
}
$iconHash = (Get-FileHash -LiteralPath $IconPath -Algorithm SHA256).Hash.ToLower()
if ($iconHash -ne '83d438a861c0f85a8c638c5a458a82a6a285f0ecd94d81e0a277e165166a2751') {
  throw 'الأيقونة ليست المعتمدة (بصمة مختلفة).'
}
$uninstallScript = Join-Path $PSScriptRoot 'uninstall-onyx-rust.ps1'
if (-not (Test-Path -LiteralPath $uninstallScript -PathType Leaf)) {
  throw "سكربت إلغاء التثبيت غير موجود بجانب المثبت: $uninstallScript"
}
if (-not $env:LOCALAPPDATA -or -not $env:APPDATA) {
  throw 'LOCALAPPDATA/APPDATA غير معرّفة؛ هذا السكربت لويندوز فقط.'
}
# المسار الافتراضي المؤكد على C حصرًا (قرار عبد الله 2026-12-20):
# LOCALAPPDATA على محرك آخر = رفض صريح، لا تثبيت صامت في مكان آخر.
if ($env:LOCALAPPDATA -notmatch '^C:[\\]Users[\\][^\\]+[\\]AppData[\\]Local$') {
  throw "رفض: التثبيت في المسار الافتراضي على C فقط (C:\Users\<user>\AppData\Local\ONYX\ONYX-RUST)، وLOCALAPPDATA الحالي: $env:LOCALAPPDATA"
}
$desktop = [Environment]::GetFolderPath('Desktop')
if (-not $desktop) { throw 'مجلد سطح المكتب غير معروف على هذا الجهاز.' }

# نفس تخطيط المثبّت الحقيقي: ONYX\ONYX-RUST\Application
$root = Join-Path $env:LOCALAPPDATA 'ONYX\ONYX-RUST'
$appDir = Join-Path $root 'Application'
$versionDir = Join-Path $appDir $Version
$exeDest = Join-Path $appDir 'onyx-rust.exe'
$iconDest = Join-Path $appDir 'onyx-rust-icon.ico'
if ($PSCmdlet.ShouldProcess($appDir, 'Install ONYX RUST (per-user)')) {
  New-Item -ItemType Directory -Force -Path $versionDir | Out-Null
  Copy-Item -LiteralPath $ExePath -Destination $exeDest -Force
  Copy-Item -LiteralPath $IconPath -Destination $iconDest -Force
  Copy-Item -LiteralPath $uninstallScript -Destination (Join-Path $versionDir 'uninstall-onyx-rust.ps1') -Force
  $shell = New-Object -ComObject WScript.Shell
  foreach ($linkPath in @(
      (Join-Path $desktop 'ONYX RUST.lnk'),
      (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\ONYX RUST.lnk'))) {
    $linkDir = Split-Path -Parent $linkPath
    if (-not (Test-Path -LiteralPath $linkDir)) {
      New-Item -ItemType Directory -Force -Path $linkDir | Out-Null
    }
    $lnk = $shell.CreateShortcut($linkPath)
    $lnk.TargetPath = $exeDest
    $lnk.WorkingDirectory = $appDir
    $lnk.IconLocation = "$iconDest,0"
    $lnk.Description = 'ONYX RUST'
    $lnk.Save()
  }
  $unKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\ONYX RUST'
  New-Item -Path $unKey -Force | Out-Null
  Set-ItemProperty $unKey DisplayName 'ONYX RUST'
  Set-ItemProperty $unKey DisplayVersion $Version
  Set-ItemProperty $unKey Publisher 'ONYX RUST'
  Set-ItemProperty $unKey InstallLocation $root
  Set-ItemProperty $unKey DisplayIcon $iconDest
  Set-ItemProperty $unKey UninstallString "powershell -ExecutionPolicy Bypass -File `"$versionDir\uninstall-onyx-rust.ps1`""
  Set-ItemProperty $unKey NoModify 1 -Type DWord
  Set-ItemProperty $unKey NoRepair 1 -Type DWord
  Write-Host "ONYX RUST $Version installed to $appDir"
} else {
  Write-Host "WhatIf: المدخلات صالحة. كان سيُثبَّت ONYX RUST $Version في $appDir مع اختصارين ومدخل إلغاء تثبيت. لم يُكتب شيء."
}
