#!/usr/bin/env python3
"""TEAM16 إثبات حي محلي: fetch/XHR داخل عامل مشترك.

طلبات العامل المشترك الفرعية تتجاوز معالجي موارد CEF
(مقاس TEAM15)، فالحارس المسبوق لسكربته يلفّ fetch و
XMLHttpRequest (وWebSocket كما TEAM15) وقرار كل طلب
http/https من Rust عبر BroadcastChannel لحارس عارض
الصفحة المنشئة برمز بروفايل/خاصة: محجوب لا يصل
الخادم، شرعي يصل بطريقته وترويساته، redirect يُخدم
محليًا، removeparam يعيد الكتابة، استثناء @@ يمر،
XHR متزامن يفشل مغلقًا، وShields مطفأة/خاصة بلا
فلاتر العادية تمرّر. محلي Linux/CEF/Xvfb فقط؛ لا
جهاز ولا تثبيت ولا Windows ولا ادعاء توأم Brave.
"""
import http.server
import os
import shutil
import subprocess
import sys
import threading
import time
import urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-team16"))
BASE = os.path.expanduser("~/.cache/onyx-team16-sharedworker-%d"
                          % os.getpid())
HITS = []  # (method, path, x-probe header, body)
LOCK = threading.Lock()
RESULTS = []

FILTERS = """/sw-fetch-track*$xmlhttprequest
/sw-xhr-track*$xmlhttprequest
/sw-post-track*$xmlhttprequest
/sw-allowed*$xmlhttprequest
@@/sw-allowed*$xmlhttprequest
/sw-redir*$xmlhttprequest,redirect=noop.json
/sw-rewrite*$xmlhttprequest,removeparam=utm_*
/ws-track*$websocket
"""

PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>team16</title></head><body>
<script>
function beacon(p){fetch(p).catch(function(){});}
var sw = new SharedWorker('/shared.js');
sw.port.onmessage = function(e){ beacon('/beacon-' + e.data); };
sw.port.start();
var sw2 = new SharedWorker('/shared.js');
sw2.port.onmessage = function(e){ beacon('/beacon2-' + e.data); };
sw2.port.start();
setTimeout(function(){ beacon('/beacon-done'); }, 6000);
</script></body></html>"""

# العامل يبلّغ عبر port وحده؛ بلاغاته لا تلوّث قياس
# وصول طلباته نفسها إلى الخادم.
SHARED = """'use strict';
var strictOk = 'strict-broken';
try { onyxUndeclaredProbe = 1; } catch(e) { strictOk = 'strict-ok'; }
var ports = [];
var queuedReports = [];
function report(s){
  if (!ports.length) { queuedReports.push(s); return; }
  ports.forEach(function(p){ p.postMessage(s); });
}
function fetchProbe(name, path, init) {
  fetch(path, init).then(function(r){
    return r.text().then(function(t){
      report(name + '-' + r.status + '-' +
             t.replace('{}', 'json').replace(/[^A-Za-z0-9-]/g, ''));
    });
  }).catch(function(e){
    report(name + '-rejected-' + e.name);
  });
}
fetchProbe('fetch-track', '/sw-fetch-track');
fetchProbe('fetch-ok', '/sw-ok');
fetchProbe('fetch-post-ok', '/sw-post-ok',
  {method:'POST', headers:{'X-Probe':'fetch-post'},
   body:'hello-post'});
fetchProbe('fetch-post-track', '/sw-post-track',
  {method:'POST', body:'secret-post'});
fetchProbe('fetch-allowed', '/sw-allowed');
fetchProbe('fetch-redir', '/sw-redir');
fetchProbe('fetch-rewrite', '/sw-rewrite?utm_source=x&keep=1');
fetchProbe('fetch-data', 'data:text/plain,dataok');
function xhrProbe(name, path, sync) {
  try {
    var x = new XMLHttpRequest();
    x.open('GET', path, !sync);
    x.setRequestHeader('X-Probe', name);
    x.onload = function(){
      report(name + '-load-' + this.status + '-' + this.readyState +
             '-' + String(this.responseText)
               .replace('{}', 'json').replace(/[^A-Za-z0-9-]/g, ''));
    };
    x.onerror = function(){
      report(name + '-error-' + this.status + '-' + this.readyState);
    };
    x.send();
    if (sync)
      report(name + '-sync-' + x.status + '-' +
             String(x.responseText).replace('{}', 'json').replace(/[^A-Za-z0-9-]/g, ''));
  } catch(e) {
    report(name + '-throw-' + e.name);
  }
}
xhrProbe('xhr-track', '/sw-xhr-track', false);
xhrProbe('xhr-ok', '/sw-xhr-ok', false);
xhrProbe('xhr-redir', '/sw-redir', false);
xhrProbe('xhr-sync-track', '/sw-xhr-track', true);
xhrProbe('xhr-sync-ok', '/sw-xhr-ok', true);
try {
  var bad = new WebSocket('ws://' + location.host + '/ws-track-shared');
  bad.onopen = function(){ report('shared-ws-track-open'); };
  bad.onerror = function(){ report('shared-ws-track-error'); };
  bad.onclose = function(e){
    report('shared-ws-track-close-' + e.code); };
} catch(e) { report('shared-ws-track-throw'); }
var connects = 0;
onconnect = function(e) {
  connects++;
  ports.push(e.ports[0]);
  queuedReports.forEach(function(s){ e.ports[0].postMessage(s); });
  queuedReports = [];
  e.ports[0].postMessage(
    'shared-location-' + location.pathname.replace(/\\//g, '_') +
    '-connects-' + connects + '-' + strictOk);
};
"""


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def handle_error(self, *args):
        pass

    def _send(self, body, ctype="text/plain"):
        if isinstance(body, str):
            body = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _handle(self):
        length = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(length).decode("utf-8", "replace") \
            if length else ""
        with LOCK:
            HITS.append((self.command, self.path,
                         self.headers.get("X-Probe", ""), body))
        path = urllib.parse.urlparse(self.path).path
        if self.headers.get("Upgrade", "").lower() == "websocket":
            self.send_response(400)
            self.send_header("Content-Length", "0")
            self.end_headers()
            self.close_connection = True
        elif path == "/page":
            self._send(PAGE, "text/html; charset=utf-8")
        elif path == "/shared.js":
            self._send(SHARED, "text/javascript")
        else:
            self._send("ok")

    do_GET = _handle
    do_POST = _handle


def hits():
    with LOCK:
        return list(HITS)


def paths():
    return [h[1] for h in hits()]


def clear():
    with LOCK:
        HITS.clear()


def start_xvfb():
    for n in range(700 + os.getpid() % 150, 1000):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", disp, "-screen", "0", "1280x800x24"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb")


def run_host(display, args, hold=14):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    try:
        out, _ = proc.communicate(timeout=hold + 90)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    profile = os.path.join(BASE, "profile")
    os.makedirs(profile)
    with open(os.path.join(profile, "filters.txt"), "w") as f:
        f.write(FILTERS)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    page = "--url=http://127.0.0.1:%d/page" % port
    base_args = ["--profile-dir=" + profile, "--no-restore"]
    try:
        # 1) Shields مفعلة + فلاتر بروفايل النافذة
        clear()
        rc, out = run_host(display, base_args + [page,
                                                 "--hold-seconds=14"])
        hs, ps = hits(), paths()
        print("run1 hits:", hs)
        print("run1 log:", [ln for ln in out.splitlines() if any(
            k in ln for k in ("SHARED_WORKER", "BLOCKED",
                              "SHIELDS_DECISION"))])
        check("run1 exit 0", rc == 0, rc)
        check("shared worker guard installed",
              "SHARED_WORKER_GUARD_INSTALLED" in out, out[-1200:])
        check("fetch blocked never reaches server + rejects TypeError",
              not any(p.startswith("/sw-fetch-track") for p in ps) and
              "/beacon-fetch-track-rejected-TypeError" in ps, ps)
        check("legit fetch reaches server and returns body",
              "/sw-ok" in ps and "/beacon-fetch-ok-200-ok" in ps, ps)
        check("legit fetch POST method/header/body preserved",
              any(h[0] == "POST" and h[1] == "/sw-post-ok" and
                  h[2] == "fetch-post" and h[3] == "hello-post"
                  for h in hs) and
              "/beacon-fetch-post-ok-200-ok" in ps, hs)
        check("blocked fetch POST never reaches server",
              not any(p.startswith("/sw-post-track") for p in ps) and
              "/beacon-fetch-post-track-rejected-TypeError" in ps, ps)
        check("@@ exception fetch reaches server",
              "/sw-allowed" in ps and
              "/beacon-fetch-allowed-200-ok" in ps, ps)
        check("fetch $redirect served locally, never reaches server",
              not any(p.startswith("/sw-redir") for p in ps) and
              "/beacon-fetch-redir-200-json" in ps, ps)
        check("fetch $removeparam rewrites url before server",
              "/sw-rewrite?keep=1" in ps and
              not any("utm_source" in p for p in ps) and
              "/beacon-fetch-rewrite-200-ok" in ps, ps)
        check("fetch data: passes native (outside adblock)",
              "/beacon-fetch-data-200-dataok" in ps, ps)
        check("XHR blocked never reaches server, error status0 rs4",
              not any(p.startswith("/sw-xhr-track") for p in ps) and
              "/beacon-xhr-track-error-0-4" in ps, ps)
        check("legit XHR reaches server with header, load 200 rs4",
              any(h[1] == "/sw-xhr-ok" and h[2] == "xhr-ok"
                  for h in hs) and
              "/beacon-xhr-ok-load-200-4-ok" in ps, hs)
        check("XHR $redirect served locally load 200 {}",
              "/beacon-xhr-redir-load-200-4-json" in ps, ps)
        check("sync XHR fail-closed (blocked and legit alike)",
              "/beacon-xhr-sync-track-throw-NetworkError" in ps and
              "/beacon-xhr-sync-ok-throw-NetworkError" in ps, ps)
        check("websocket still blocked via guard (TEAM15 regression)",
              not any(p.startswith("/ws-track-shared") for p in ps) and
              "/beacon-shared-ws-track-error" in ps and
              "/beacon-shared-ws-track-close-1006" in ps, ps)
        check("blocked logged type=xmlhttprequest via renderer guard",
              out.count("type=xmlhttprequest via=renderer-guard") >= 3,
              out[-1500:])
        check("sharing+location+strict preserved, script fetched once",
              any("shared-location-_shared.js-connects-2-strict-ok"
                  in p for p in ps) and ps.count("/shared.js") == 1, ps)

        # 2) Shields مطفأة للموقع: لا حارس، الكل يمر
        #    بما فيه XHR المتزامن الأصلي.
        with open(os.path.join(profile, "profile.txt"), "w") as f:
            f.write("site=127.0.0.1;false;2;2;2;0;0;false;0;true\n")
        clear()
        rc, out = run_host(display, base_args + [page,
                                                 "--hold-seconds=14"])
        ps = paths()
        print("shields-off hits:", ps)
        check("shields-off exit 0", rc == 0, rc)
        check("shields off: guard skipped logged",
              "SHARED_WORKER_GUARD_SKIPPED" in out and
              "shields=off" in out, out[-1200:])
        check("shields off: blocked-by-filter fetch/XHR reach server",
              "/sw-fetch-track" in ps and "/sw-xhr-track" in ps and
              "/beacon-fetch-track-200-ok" in ps, ps)
        check("shields off: sync XHR native works",
              "/beacon-xhr-sync-ok-sync-200-ok" in ps, ps)
        os.remove(os.path.join(profile, "profile.txt"))

        # 3) خاصة: بروفايلها المؤقت بلا فلاتر العادية؛
        #    حارسها مركّب برمزها والشرعي والمحجوب-بالعادية
        #    يمران، فلا تسرب قرار بروفايل النافذة العادية.
        clear()
        rc, out = run_host(display, base_args + ["--private", page,
                                                 "--hold-seconds=14"])
        ps = paths()
        print("private hits:", ps)
        print("private log:", [ln for ln in out.splitlines() if any(
            k in ln for k in ("SHARED_WORKER", "BLOCKED"))])
        check("private exit 0", rc == 0, rc)
        check("private shared worker guard installed (own token)",
              "SHARED_WORKER_GUARD_INSTALLED" in out, out[-1200:])
        check("private legit fetch/XHR work",
              "/beacon-fetch-ok-200-ok" in ps and
              "/beacon-xhr-ok-load-200-4-ok" in ps, ps)
        check("private does not inherit normal profile filters",
              "/sw-fetch-track" in ps and
              "/beacon-fetch-track-200-ok" in ps, ps)
    finally:
        xvfb.terminate()
        server.shutdown()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
