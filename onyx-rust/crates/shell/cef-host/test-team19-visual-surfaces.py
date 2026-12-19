#!/usr/bin/env python3
"""TEAM19: لقطات مقارنة نفس المقاس لأسطح HTML الحية
(محفظة/كلمات مرور/إشارات/تنزيلات/NTP) مقابل الصور
المعتمدة المقصوصة 1344x666، مع MAE كامل لكل سطح.
الHTML من ثنائي onyx-rust نفسه (--dump-*-page) واللقطة
Chromium headless محلي. محلي فقط؛ لا جهاز ولا Windows.
الاستعمال: test-team19-visual-surfaces.py [مجلد-الإخراج]
"""
import os
import shutil
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
BIN = os.environ.get("ONYX_RUST_BIN",
                     os.path.join(ROOT, "target/release/onyx-rust"))
CHROME = os.environ.get(
    "CHROME_BIN",
    os.path.expanduser(
        "~/.cache/ms-playwright/chromium_headless_shell-1259/"
        "chrome-headless-shell-linux64/chrome-headless-shell"))
OUT = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else os.path.join(HERE, "team19-shots")
W, H = 1344, 666

# السطح: (أمر dump, مرجع معتمد مقصوص)
SURFACES = {
    "ntp": (["--dump-start-page", "--clock=05:16", "--period=م",
             "--greeting=نهارك سعيد"],
            "team18-ntp-shots/approved-ntp-1344x666.png"),
    "wallet": (["--dump-wallet-page"],  # + --profile لاحقًا
               "team18-wallet-shots/approved-wallet-1344x666.png"),
    "passwords": (["--dump-passwords-page"],
                  "team18-passwords-shots/approved-passwords-1344x666.png"),
    "bookmarks": (["--dump-bookmarks-page"],  # + --profile/add لاحقًا
                  "team18-bookmarks-shots/target-content-1344x666.png"),
    "downloads": (["--dump-downloads-page"],  # + --profile لاحقًا
                  "team18-downloads-shots/approved-downloads-1344x666.png"),
}


def fixture(base):
    wallet = os.path.join(base, "wallet")
    os.makedirs(wallet)
    open(os.path.join(wallet, "wallet.vault"), "w").close()
    downloads = os.path.join(base, "downloads")
    os.makedirs(downloads)
    with open(os.path.join(downloads, "downloads.txt"), "w") as f:
        # نفس بذرة TEAM18 حرفيًا (ترتيب الحقول/الصفوف).
        f.write("1\t0\thttps://example.com/report.pdf\treport.pdf"
                "\t204800\t204800\tcomplete\n")
        f.write("2\t0\thttps://example.com/big.iso\tbig.iso"
                "\t100000000\t400000000\tinterrupted\n")
    return wallet, downloads


def mae(a_path, b_path):
    a = np.asarray(Image.open(a_path).convert("RGB"), dtype=np.float32)
    b = np.asarray(Image.open(b_path).convert("RGB"), dtype=np.float32)
    assert a.shape == b.shape, (a.shape, b.shape)
    return float(np.abs(a - b).mean())


def main():
    os.makedirs(OUT, exist_ok=True)
    base = tempfile.mkdtemp(prefix="team19-")
    wallet_dir, downloads_dir = fixture(base)
    extra = {
        "wallet": ["--profile=" + wallet_dir],
        "bookmarks": ["--profile=" + os.path.join(base, "bookmarks"),
                      "--add-title=Example",
                      "--add-url=https%3A%2F%2Fexample.com",
                      "--add-folder=read"],
        "downloads": ["--profile=" + downloads_dir],
    }
    results = {}
    for name, (args, ref_rel) in SURFACES.items():
        html = subprocess.run([BIN] + args + extra.get(name, []),
                              capture_output=True, text=True, check=True).stdout
        html_path = os.path.join(OUT, name + ".html")
        with open(html_path, "w") as f:
            f.write(html)
        shot = os.path.join(OUT, name + "-1344x666.png")
        subprocess.run(
            [CHROME, "--headless", "--disable-gpu", "--no-sandbox",
             "--hide-scrollbars", "--force-device-scale-factor=1",
             "--window-size=%d,%d" % (W, H),
             "--virtual-time-budget=3000",
             "--screenshot=" + shot, "file://" + html_path],
            capture_output=True, timeout=120)
        ref = os.path.join(HERE, ref_rel)
        m = mae(ref, shot)
        results[name] = m
        # مقارنة: معتمد فوق / كود تحت بفاصل ذهبي، وتراكب 50%.
        a = Image.open(ref).convert("RGB")
        b = Image.open(shot).convert("RGB")
        comp = Image.new("RGB", (W, H * 2 + 4), (255, 204, 0))
        comp.paste(a, (0, 0))
        comp.paste(b, (0, H + 4))
        comp.save(os.path.join(OUT, "comparison-" + name + "-1344x666.png"))
        Image.blend(a, b, 0.5).save(
            os.path.join(OUT, "overlay50-" + name + "-1344x666.png"))
        print("%-10s MAE %6.2f  html %d bytes" % (name, m, len(html)))
    shutil.rmtree(base, ignore_errors=True)
    print("mean MAE %.2f" % (sum(results.values()) / len(results)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
