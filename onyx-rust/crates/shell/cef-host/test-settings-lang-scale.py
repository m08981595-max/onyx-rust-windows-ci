#!/usr/bin/env python3
"""Real-click proof: settings sections are independent views,
Arabic<->English flips direction + window controls, responsive
chrome scale, downloads panel. Local Linux/CEF/Xvfb only; device
proof is separate. Screenshots in scale-shots/."""
import os, shutil, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from xtest_shim import XTestShim

RUN = os.path.expanduser('~/.cache/cef-spike-work/run')
BIN = os.environ.get('ONYX_BIN', os.path.join(RUN, 'onyx-scale-print'))
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'scale-shots')
os.makedirs(OUT, exist_ok=True)
fails = []
def check(name, ok, extra=''):
    print(('PASS ' if ok else 'FAIL ') + name + (' ' + extra if extra else ''))
    if not ok: fails.append(name)

def launch(disp, w, h, lang, url, hold=90, seed_downloads=False):
    prof = f'/tmp/onyx-qa-profile-{lang}-{w}'
    shutil.rmtree(prof, ignore_errors=True); os.makedirs(prof)
    open(prof + '/profile.txt', 'w').write(f'version=1\nlanguage={lang}\n')
    if seed_downloads:
        now = int(time.time())
        open(prof + '/downloads.txt', 'w').write(
            f'7\t{now}\thttps://example.com/big.zip\tbig.zip\t5242880\t10485760\tin_progress\n'
            f'6\t{now}\thttps://example.com/a.pdf\ta.pdf\t204800\t204800\tcomplete\n')
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX='1', DISPLAY=disp)
    log = open(f'/tmp/onyx-qa-{lang}-{w}.log', 'w')
    p = subprocess.Popen([BIN, f'--width={w}', f'--height={h}',
                          '--profile-dir=' + prof, '--lang=' + lang,
                          f'--hold-seconds={hold}', '--no-restore',
                          '--tabs=1', '--url=' + url],
                         cwd=RUN, env=env, stdout=log, stderr=subprocess.STDOUT)
    return p, prof, log.name

def shot(disp, w, h, name):
    subprocess.run(['ffmpeg', '-y', '-loglevel', 'error', '-f', 'x11grab',
                    '-video_size', f'{w}x{h}', '-i', disp, '-frames:v', '1',
                    os.path.join(OUT, name)], check=False)
    print('shot', name)

def wait_log(path, needle, timeout=40):
    end = time.time() + timeout
    while time.time() < end:
        try:
            if needle in open(path, errors='ignore').read(): return True
        except FileNotFoundError: pass
        time.sleep(0.5)
    return False

def run_case(disp, w, h, lang, url, name, clicks=(), seed=False):
    p, prof, log = launch(disp, w, h, lang, url, seed_downloads=seed)
    ok = wait_log(log, 'bridge=injected', 60)
    check(f'{name} chrome bridge', ok)
    time.sleep(4)
    shot(disp, w, h, name + '.png')
    xt = XTestShim(disp)
    for label, x, y, needle, shotname in clicks:
        xt.click(x, y); time.sleep(2.5)
        if needle: check(f'{name} click {label}', wait_log(log, needle, 10))
        if shotname: shot(disp, w, h, shotname + '.png')
    p.terminate()
    try: p.wait(timeout=15)
    except Exception: p.kill()
    return log

disp = ':181'
xv = subprocess.Popen(['Xvfb', disp, '-screen', '0', '1920x1080x24'],
                      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(1.5)
try:
    # Arabic 1280 settings overview, then click sections in nav.
    # Nav is RTL: right side. Section rows start below brand.
    log = run_case(disp, 1280, 800, 'ar', 'onyx://settings',
                   'settings-ar-1280-overview', clicks=[
                       ('appearance', 1150, 245, None, 'settings-ar-appearance'),
                       ('privacy', 1150, 380, None, 'settings-ar-privacy'),
                       ('languages', 1150, 605, None, 'settings-ar-languages'),
                   ])
    # English 1280 settings (nav left) + NTP
    run_case(disp, 1280, 800, 'en', 'onyx://settings',
             'settings-en-1280-overview', clicks=[
                 ('appearance', 130, 245, None, 'settings-en-appearance'),
                 ('languages', 130, 605, None, 'settings-en-languages'),
             ])
    run_case(disp, 1280, 800, 'ar', 'onyx://newtab', 'ntp-ar-1280')
    run_case(disp, 1280, 800, 'en', 'onyx://newtab', 'ntp-en-1280')
    run_case(disp, 800, 600, 'ar', 'onyx://newtab', 'ntp-ar-800-narrow')
    run_case(disp, 1920, 1080, 'en', 'onyx://newtab', 'ntp-en-1920-wide')
    # Downloads panel: seed active download, panel auto-opens.
    run_case(disp, 1280, 800, 'ar', 'onyx://newtab',
             'downloads-ar-panel', seed=True, clicks=[
                 ('dl-icon', 297, 102, 'DOWNLOAD_PANEL open',
                  'downloads-ar-panel-open'),
                 ('dl-icon-again', 297, 102, None, None),
                 ('dl-cancel', 465, 330, 'DOWNLOAD_CONTROL cancel',
                  'downloads-ar-cancel'),
                 ('dl-close-x', 305, 165, 'DOWNLOAD_PANEL closed',
                  'downloads-ar-closed-x'),
                 ('dl-icon-reopen', 297, 102, 'DOWNLOAD_PANEL open',
                  'downloads-ar-reopen'),
                 ('dl-outside', 900, 500, None,
                  'downloads-ar-outside-close'),
             ])
finally:
    xv.terminate()
print('FAILS', fails)
sys.exit(1 if fails else 0)
