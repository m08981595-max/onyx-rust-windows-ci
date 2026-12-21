#!/usr/bin/env python3
"""إثبات حي WAVE14E: scriptlets يوتيوب في Shields المدمج.

جزآن:
1) صفحة اصطناعية محلية تحاكي بنية playerResponse (نفس
   قواعد scriptlet المدمجة لكن على 127.0.0.1 عبر
   filters.txt): إسناد ytInitialPlayerResponse بعد
   الحقن، JSON.parse، وfetch().json() — الحكم من
   beacons الصفحة لما وصل خادمنا: مفاتيح الإعلان
   محذوفة/مثبتة undefined وبقية البيانات سليمة.
2) YouTube حقيقي على الإنترنت بمضيف stage6/Xvfb:
   سجل BLOCKED لنقاط الإعلان ولقطة شاشة (ffmpeg
   x11grab) تُفحص بصريًا. لا ادعاء «إلغاء كامل»:
   إن لم يُقدَّم إعلان أصلًا لهذا الـIP/الجلسة فالدليل
   هو حجب نقاط الإعلان + عمل الفيديو في اللقطة فقط.

الاستعمال:
  ONYX_STAGE6_BIN=~/.cache/cef-spike-work/run/onyx-wave14e-stage6 \
      python3 test-wave14e-youtube-adblock.py [--skip-youtube]
مستوى الإثبات: محلي Linux CEF/Xvfb عند Muse فقط.
"""
import http.server
import json
import os
import shutil
import subprocess
import sys
import threading
import time
import urllib.parse

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_STAGE6_BIN", os.path.join(RUN, "onyx-wave14e-stage6"))
BASE = os.path.expanduser("~/.cache/onyx-wave14e-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOT = os.environ.get(
    "ONYX_WAVE14E_SHOT",
    os.path.expanduser("~/workspace/brave-rust/crates/shell/cef-host/wave14e-shots/youtube.png"),
)
YT_URL = os.environ.get(
    "ONYX_YT_URL",
    "https://www.youtube.com/watch?v=dQw4w9WgXcQ&autoplay=1&mute=1",
)
HITS = []
LOCK = threading.Lock()

FILTERS = """\
127.0.0.1##+js(json-prune, [].playerResponse.adPlacements [].playerResponse.playerAds playerResponse.adPlacements playerResponse.playerAds playerResponse.adSlots adPlacements playerAds adSlots)
127.0.0.1##+js(set, ytInitialPlayerResponse.adPlacements, undefined)
127.0.0.1##+js(set, ytInitialPlayerResponse.playerAds, undefined)
127.0.0.1##+js(set, ytInitialPlayerResponse.adSlots, undefined)
"""

PAGE = """<!doctype html><html><head><meta charset=utf-8><title>yt-like</title></head>
<body><h1 id=content>video page</h1>
<script>
function beacon(p){ fetch(p).catch(function(){}); }
// إسناد بعد الحقن المبكر كما inline script في YouTube
var ytInitialPlayerResponse = {
  adPlacements: [{ad:1}], playerAds: [{ad:1}], adSlots: [{ad:1}],
  videoDetails: {title: "keep-me"}, streamingData: {formats: [1,2]}
};
var parsed = JSON.parse('{"playerResponse":{"adPlacements":[1],"playerAds":[1],"adSlots":[1],"streamingData":{"formats":[9]}},"adPlacements":[1]}');
var arr = JSON.parse('[{"playerResponse":{"adPlacements":[1],"keep":7}}]');
window.addEventListener('load', function(){
  beacon('/beacon-initial-' + (
    ytInitialPlayerResponse.adPlacements === undefined &&
    ytInitialPlayerResponse.playerAds === undefined &&
    ytInitialPlayerResponse.adSlots === undefined &&
    ytInitialPlayerResponse.videoDetails.title === 'keep-me' &&
    ytInitialPlayerResponse.streamingData.formats.length === 2
    ? 'pruned' : 'bad'));
  beacon('/beacon-parse-' + (
    !('adPlacements' in parsed) &&
    !('adPlacements' in parsed.playerResponse) &&
    !('playerAds' in parsed.playerResponse) &&
    parsed.playerResponse.streamingData.formats[0] === 9
    ? 'pruned' : 'bad'));
  beacon('/beacon-array-' + (
    !('adPlacements' in arr[0].playerResponse) && arr[0].playerResponse.keep === 7
    ? 'pruned' : 'bad'));
  fetch('/player.json').then(function(r){ return r.json(); }).then(function(j){
    beacon('/beacon-fetch-' + (
      !('adPlacements' in j.playerResponse) &&
      j.playerResponse.videoDetails.title === 'keep-me'
      ? 'pruned' : 'bad'));
  }).catch(function(){ beacon('/beacon-fetch-error'); });
  beacon('/beacon-content-' +
    (getComputedStyle(document.getElementById('content')).display !== 'none'
     ? 'visible' : 'hidden'));
});
</script></body></html>"""

PLAYER_JSON = json.dumps({
    "playerResponse": {
        "adPlacements": [{"ad": 1}], "playerAds": [{"ad": 1}],
        "videoDetails": {"title": "keep-me"},
    }
})


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        with LOCK:
            HITS.append(self.path)
        path = urllib.parse.urlparse(self.path).path
        if path == "/page":
            body, ctype = PAGE.encode(), "text/html; charset=utf-8"
        elif path == "/player.json":
            body, ctype = PLAYER_JSON.encode(), "application/json"
        else:
            body, ctype = b"ok", "text/plain"
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


CHECKS = []


def check(name, ok, detail=""):
    CHECKS.append(ok)
    print("%s %s%s" % ("PASS" if ok else "FAIL", name,
                       (" :: " + detail) if detail and not ok else ""))


def run_host(display, args, hold, shot_at=None):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1",
               DISPLAY=display, ONYX_PROFILE_DIR=PROFILE)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    if shot_at:
        time.sleep(shot_at)
        os.makedirs(os.path.dirname(SHOT), exist_ok=True)
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
             "-video_size", "1280x800", "-i", display,
             "-frames:v", "1", SHOT],
            timeout=30)
    try:
        out, _ = proc.communicate(timeout=hold + 90)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out or ""


def main():
    global PROFILE
    skip_yt = "--skip-youtube" in sys.argv
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    with open(os.path.join(PROFILE, "filters.txt"), "w") as f:
        f.write(FILTERS)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("gpc_enabled=false\n")

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()

    display = ":%d" % (230 + os.getpid() % 20)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    try:
        rc, out = run_host(
            display,
            ["--profile-dir=" + PROFILE,
             "--url=http://127.0.0.1:%d/page" % port,
             "--hold-seconds=12", "--no-restore"], hold=12)
        with LOCK:
            paths = list(HITS)
        check("synthetic exit 0", rc == 0, "rc=%r" % rc)
        for tag in ("initial", "parse", "array", "fetch"):
            check("yt-like %s ad keys pruned, content kept" % tag,
                  "/beacon-%s-pruned" % tag in paths, repr(paths))
        check("yt-like content visible",
              "/beacon-content-visible" in paths, repr(paths))

        if not skip_yt:
            # بروفايل نظيف بلا فلاتر مخصصة: المدمج وحده.
            yt_profile = os.path.join(BASE, "yt-profile")
            os.makedirs(yt_profile)
            with open(os.path.join(yt_profile, "profile.txt"), "w") as f:
                f.write("gpc_enabled=false\n")
            PROFILE = yt_profile
            rc, out = run_host(
                display,
                ["--profile-dir=" + yt_profile, "--url=" + YT_URL,
                 "--hold-seconds=75", "--no-restore",
                 # بيئة Muse خلف وكيل TLS بشهادة لا يثق بها
                 # CEF (ERR_CERT_AUTHORITY_INVALID مقاس)؛
                 # مفتاح اختبار فقط لا سلوك منتج.
                 "--ignore-certificate-errors",
                 "--autoplay-policy=no-user-gesture-required"],
                hold=75, shot_at=55)
            blocked = [ln for ln in out.splitlines() if "BLOCKED" in ln]
            print("YT blocked lines (%d):" % len(blocked))
            for ln in blocked[:20]:
                print("  " + ln[:200])
            check("youtube exit 0", rc == 0, "rc=%r" % rc)
            check("youtube screenshot captured",
                  os.path.exists(SHOT) and os.path.getsize(SHOT) > 10000,
                  SHOT)
            ad_blocked = [ln for ln in blocked if any(
                k in ln for k in ("doubleclick", "pagead", "stats/ads",
                                  "googlesyndication", "googleadservices",
                                  "get_midroll"))]
            print("YT ad-endpoint blocked lines: %d" % len(ad_blocked))
            # لا PASS/FAIL على عدد محجوب: قد لا يُقدَّم إعلان
            # لهذه الجلسة أصلًا؛ الحكم البصري على اللقطة
            # والسجل في الوثيقة، لا ادعاء إلغاء كامل هنا.
            with open(os.path.join(os.path.dirname(SHOT), "youtube.log"), "w") as f:
                f.write(out)
    finally:
        xvfb.terminate()
        server.shutdown()
        shutil.rmtree(BASE, ignore_errors=True)

    passed = sum(CHECKS)
    print("RESULT %d/%d passed" % (passed, len(CHECKS)))
    return 0 if passed == len(CHECKS) else 1


if __name__ == "__main__":
    sys.exit(main())
