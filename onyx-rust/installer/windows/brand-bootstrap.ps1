# ONYX RUST - rebrand CEF bootstrap.exe resources in place.
#
# onyx-rust.exe in the payload is CEF's official bootstrap (sandbox
# model). Its stock resources say "CEF Bootstrap Application" with a
# Chromium icon, which is what Explorer/taskbar/Alt-Tab showed. This
# script replaces only the icon group/images and VERSIONINFO with the
# approved ONYX RUST icon and product strings, via the documented
# BeginUpdateResource/UpdateResource/EndUpdateResource APIs. Code,
# imports and the RunWinMain loading contract are untouched; the
# caller must still prove install+launch after branding (CI does).
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$ExePath,
    [Parameter(Mandatory = $true)][string]$IconPath,
    [Parameter(Mandatory = $true)][string]$Version
)
$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+\.\d+$') {
    throw "Version must be four numeric components, got: $Version"
}
foreach ($p in @($ExePath, $IconPath)) {
    if (-not (Test-Path -LiteralPath $p -PathType Leaf)) {
        throw "missing file: $p"
    }
}

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

public static class OnyxBrandBootstrap {
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr BeginUpdateResource(string file, bool deleteExisting);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool UpdateResource(IntPtr handle, IntPtr type, IntPtr name,
        ushort language, byte[] data, uint size);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool EndUpdateResource(IntPtr handle, bool discard);

    const int RT_ICON = 3;
    const int RT_GROUP_ICON = 14;
    const int RT_VERSION = 16;
    const ushort LANG_EN_US = 0x0409;

    static void Put(IntPtr h, int type, int name, byte[] data) {
        if (!UpdateResource(h, (IntPtr)type, (IntPtr)name, LANG_EN_US,
                            data, (uint)data.Length))
            throw new InvalidOperationException(
                "UpdateResource type=" + type + " name=" + name +
                " failed, Win32 error " + Marshal.GetLastWin32Error());
    }

    // Parse the approved .ico and emit RT_ICON images + RT_GROUP_ICON.
    static void BrandIcon(IntPtr h, string iconPath) {
        byte[] ico = File.ReadAllBytes(iconPath);
        if (ico.Length < 6 || BitConverter.ToUInt16(ico, 0) != 0 ||
            BitConverter.ToUInt16(ico, 2) != 1)
            throw new InvalidOperationException("not an .ico file: " + iconPath);
        int count = BitConverter.ToUInt16(ico, 4);
        if (count < 1 || ico.Length < 6 + count * 16)
            throw new InvalidOperationException("truncated .ico: " + iconPath);
        using (var group = new MemoryStream())
        using (var gw = new BinaryWriter(group)) {
            gw.Write((ushort)0); gw.Write((ushort)1); gw.Write((ushort)count);
            for (int i = 0; i < count; i++) {
                int e = 6 + i * 16;
                int size = BitConverter.ToInt32(ico, e + 8);
                int offset = BitConverter.ToInt32(ico, e + 12);
                if (offset < 0 || size <= 0 || offset + size > ico.Length)
                    throw new InvalidOperationException("bad .ico entry " + i);
                byte[] image = new byte[size];
                Array.Copy(ico, offset, image, 0, size);
                int id = i + 1;
                Put(h, RT_ICON, id, image);
                gw.Write(ico, e, 8);            // w,h,colors,reserved,planes,bpp
                gw.Write((uint)size);
                gw.Write((ushort)id);
            }
            gw.Flush();
            byte[] groupBytes = group.ToArray();
            // 32512 is the stock CEF/Chromium group id; 1 is the
            // conventional first icon. Replace both so every shell
            // lookup path finds ONYX.
            Put(h, RT_GROUP_ICON, 32512, groupBytes);
            Put(h, RT_GROUP_ICON, 1, groupBytes);
        }
    }

    static void Align4(MemoryStream ms) {
        while (ms.Length % 4 != 0) ms.WriteByte(0);
    }
    static void WriteUtf16Z(BinaryWriter w, string s) {
        w.Write(Encoding.Unicode.GetBytes(s));
        w.Write((ushort)0);
    }
    // One VS_VERSIONINFO String child: wLength,wValueLength,wType,key,value.
    static byte[] StringEntry(string key, string value) {
        using (var ms = new MemoryStream())
        using (var w = new BinaryWriter(ms)) {
            w.Write((ushort)0);                    // wLength (patched)
            w.Write((ushort)value.Length);         // wValueLength (chars)
            w.Write((ushort)1);                    // wType = text
            WriteUtf16Z(w, key);
            Align4(ms);
            WriteUtf16Z(w, value);
            w.Flush();
            byte[] b = ms.ToArray();
            Array.Copy(BitConverter.GetBytes((ushort)b.Length), b, 2);
            return b;
        }
    }
    static byte[] Block(string key, ushort valueLength, ushort type,
                        byte[] value, List<byte[]> children) {
        using (var ms = new MemoryStream())
        using (var w = new BinaryWriter(ms)) {
            w.Write((ushort)0);
            w.Write(valueLength);
            w.Write(type);
            WriteUtf16Z(w, key);
            Align4(ms);
            if (value != null && value.Length > 0) w.Write(value);
            foreach (byte[] child in children) {
                Align4(ms);
                w.Write(child);
            }
            w.Flush();
            byte[] b = ms.ToArray();
            Array.Copy(BitConverter.GetBytes((ushort)b.Length), b, 2);
            return b;
        }
    }
    static byte[] VersionInfo(string version) {
        string[] parts = version.Split('.');
        ushort[] v = new ushort[4];
        for (int i = 0; i < 4; i++) v[i] = ushort.Parse(parts[i]);
        byte[] fixedInfo;
        using (var ms = new MemoryStream())
        using (var w = new BinaryWriter(ms)) {
            w.Write(0xFEEF04BDu);                  // dwSignature
            w.Write(0x00010000u);                  // dwStrucVersion
            w.Write((uint)((v[0] << 16) | v[1])); // dwFileVersionMS
            w.Write((uint)((v[2] << 16) | v[3])); // dwFileVersionLS
            w.Write((uint)((v[0] << 16) | v[1])); // dwProductVersionMS
            w.Write((uint)((v[2] << 16) | v[3])); // dwProductVersionLS
            w.Write(0x3Fu);                        // dwFileFlagsMask
            w.Write(0u);                           // dwFileFlags
            w.Write(0x40004u);                     // dwFileOS
            w.Write(1u);                           // dwFileType = app
            w.Write(0u);                           // dwFileSubtype
            w.Write(0u); w.Write(0u);              // dwFileDate
            w.Flush();
            fixedInfo = ms.ToArray();
        }
        var strings = new List<byte[]> {
            StringEntry("CompanyName", "ONYX"),
            StringEntry("FileDescription", "ONYX RUST"),
            StringEntry("FileVersion", version),
            StringEntry("InternalName", "onyx-rust"),
            StringEntry("LegalCopyright", "ONYX RUST"),
            StringEntry("OriginalFilename", "onyx-rust.exe"),
            StringEntry("ProductName", "ONYX RUST"),
            StringEntry("ProductVersion", version),
        };
        byte[] table = Block("040904b0", 0, 1, null, strings);
        byte[] stringFileInfo = Block("StringFileInfo", 0, 1, null,
                                      new List<byte[]> { table });
        byte[] translation = new byte[4];
        Array.Copy(BitConverter.GetBytes((ushort)0x0409), translation, 2);
        Array.Copy(BitConverter.GetBytes((ushort)1200), 0, translation, 2, 2);
        byte[] varEntry = Block("Translation", 4, 0, translation,
                                new List<byte[]>());
        byte[] varFileInfo = Block("VarFileInfo", 0, 1, null,
                                   new List<byte[]> { varEntry });
        return Block("VS_VERSION_INFO", (ushort)fixedInfo.Length, 0,
                     fixedInfo,
                     new List<byte[]> { stringFileInfo, varFileInfo });
    }

    public static void Brand(string exePath, string iconPath, string version) {
        IntPtr h = BeginUpdateResource(exePath, false);
        if (h == IntPtr.Zero)
            throw new InvalidOperationException(
                "BeginUpdateResource failed, Win32 error " +
                Marshal.GetLastWin32Error());
        bool ok = false;
        try {
            BrandIcon(h, iconPath);
            Put(h, RT_VERSION, 1, VersionInfo(version));
            ok = true;
        } finally {
            if (!EndUpdateResource(h, !ok))
                throw new InvalidOperationException(
                    "EndUpdateResource failed, Win32 error " +
                    Marshal.GetLastWin32Error());
        }
    }
}
'@

[OnyxBrandBootstrap]::Brand(
    (Resolve-Path -LiteralPath $ExePath).Path,
    (Resolve-Path -LiteralPath $IconPath).Path,
    $Version)

$info = (Get-Item -LiteralPath $ExePath).VersionInfo
if ($info.ProductName -ne 'ONYX RUST') {
    throw "branding verify failed: ProductName='$($info.ProductName)'"
}
Write-Host "branded bootstrap: ProductName=$($info.ProductName) FileDescription=$($info.FileDescription) ProductVersion=$($info.ProductVersion)"
