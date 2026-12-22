#!/usr/bin/env python3
"""SUSP-01/TEAM11: حماية نموذج/صوت من التعليق بقياس طازج.

محلي فقط (127.0.0.1 + Xvfb): تبويب نموذج غير محفوظ
وتبويب صوت مشغّل فعلًا (beacon) لا يُعلَّقان أبدًا عبر
تكرارات، والعادي يُعلَّق في كل مرة (تحرير ذاكرة باقٍ).
عتبة خمول قصيرة (3ث) هي حالة الفشل الحتمي عند المراجع.
TEAM11: نموذج وسّخه سكربت ثم حجب عارضه بـXHR متزامن
فلا يرد على أي قياس — لا يُعلَّق ولو بعد 70ث (مخرج
«غير مقاس» السابق كان يعلّقه بعد 45ث خمول/15ث طلبات)،
وسجل TAB_SUSPEND_SKIPPED_PROTECTED يثبت سبب الرفض،
ولا TAB_SUSPENDED_UNMEASURED في أي تشغيلة.
لا جهاز عبد الله، لا ادعاء توأم/أسرع.
TABR-03/04/07 مجسات مشحونة: POST حالي لا يُعلَّق ولا
جسمه على القرص، contentEditable محرَّر فاقد تركيز،
نموذج داخل iframe عبر الأصل، وصوت WebAudio.
"""
import http.server
import io
import math
import os
import re
import shutil
import subprocess
import sys
import threading
import wave

RUN = os.environ.get(
    "ONYX_RUN_DIR", os.path.expanduser("~/.cache/cef-spike-work/run"))
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-stage7"))
PROFILE = "/tmp/onyx-suspend-protect-%d" % os.getpid()
BEACONS = []
GETS = []
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, ok))
    # S900CR-14/VIS2FR-08: التفصيل يطبع دائمًا لا عند
    # الفشل فقط، حتى يُقرأ هامش النجاح من السجل نفسه.
    print(("PASS " if ok else "FAIL ") + name +
          ((" | " + detail) if detail else ""), flush=True)


def tone_wav():
    buf = io.BytesIO()
    with wave.open(buf, "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(8000)
        wf.writeframes(b"".join(
            int(8000 * math.sin(2 * math.pi * 440 * i / 8000))
            .to_bytes(2, "little", signed=True)
            for i in range(8000 * 4)))
    return buf.getvalue()


TONE = tone_wav()
PAGES = {
    "/plain": "<title>Plain</title><h1>plain</h1>",
    "/form": ("<title>Form</title><input id=t value=''>"
              "<script>document.getElementById('t').value="
              "'unsaved text';</script>"),
    # REL-006: select عادي بلا selected صريح افتراضيه
    # أول خيار، فلا يجوز أن يبقى محميًا للأبد.
    "/select-clean": ("<title>SelectClean</title><select>"
                      "<option>one</option><option>two</option>"
                      "</select>"),
    "/select-changed": ("<title>SelectChanged</title>"
                        "<select id=s><option>one</option>"
                        "<option>two</option></select><script>"
                        "document.getElementById('s').selectedIndex=1"
                        "</script>"),
    "/select-explicit": ("<title>SelectExplicit</title><select>"
                         "<option>one</option>"
                         "<option selected>two</option></select>"),
    "/select-multiple-changed": (
        "<title>SelectMultipleChanged</title>"
        "<select id=s multiple><option>one</option>"
        "<option>two</option></select><script>"
        "document.getElementById('s').selectedIndex=1</script>"),
    # نموذج غير محفوظ ثم حجب العارض كليًا: قياس الحالة
    # لا يرد أبدًا، فالحماية تعتمد على غياب مخرج غير
    # المقاس لا على قياس وصل.
    "/blocked-form": ("<title>BlockedForm</title>"
                      "<input id=t value=''>"
                      "<script>document.getElementById('t').value="
                      "'unsaved then blocked';"
                      "var x=new XMLHttpRequest();"
                      "x.open('GET','/slow',false);x.send();</script>"),
    "/post-form": ("<title>PostForm</title>"
                   "<form id=f method=post action=/posted>"
                   "<input name=secret value='postbodysecret'>"
                   "</form><script>document.getElementById('f')"
                   ".submit()</script>"),
    "/posted": "<title>Posted</title><h1>posted</h1>",
    # REGR-03: صفحة نظيفة (لا نموذج/صوت) تبثّ 3 object
    # كل 30ms؛ طلبات مستنداتها معلّقة في Fetch بانتظار
    # مالكها، فبوابة TAB_SUSPEND_DEFERRED_FETCH يجب أن
    # تُمارس بسطر سجل عند عتبة الخمول لا أن تحجبها
    # حماية/قياس بائت (ترتيب المؤقّت أُصلح REGR-03).
    # REL-006.1: object واحد/30ms سباق توقيت على جهاز
    # سريع خامل (InstaBox): رد المالك يحسم قبل أن يصادف
    # مؤقّت التعليق (1ث) أي pending فيُعلَّق التبويب
    # شرعيًا بلا سطر بوابة (0/3 معزولًا، و24/1 مرتين في
    # المجموعة)؛ دفعة 3 تجعل pending قائمًا عند القرار
    # حتميًا (17-20 سطرًا/3 تشغيلات) بلا تخفيف الادعاء.
    "/fetchgate": ("<title>FetchGate</title><h1>gate</h1>"
                   "<script>var n=0;setInterval(function(){"
                   "for(var k=0;k<3;k++){"
                   "var o=document.createElement('object');"
                   "o.data='/plain?obj='+(n++);o.width=10;"
                   "o.height=10;document.body.appendChild(o)}"
                   "while(document.body.children.length>40)"
                   "document.body.removeChild("
                   "document.body.children[1])},30)</script>"),
    # REGR-02: 30 object دفعة واحدة (مجس المراجعة:
    # 26/30 timeout بمهلة 1ث تحت الحمل؛ المهلة 3ث
    # وكاش المالك يجب أن يجعلا قرار المالك هو الغالب).
    "/objects30": ("<title>Objects30</title><h1>o</h1><script>"
                   "for(var i=0;i<30;i++){var o=document"
                   ".createElement('object');o.data='/plain?o='+i;"
                   "o.width=10;o.height=10;"
                   "document.body.appendChild(o)}"
                   "fetch('/beacon?objects30-appended')</script>"),
    "/editable": ("<title>Editable</title>"
                  "<div contenteditable=true id=e></div>"
                  "<script>var e=document.getElementById('e');"
                  "e.focus();e.textContent='draft text';"
                  "e.blur()</script>"),
    "/iframe-host": ("<title>IframeHost</title>"
                     "<iframe src='http://127.0.0.2:PORT/iframe-form' "
                     "width=600 height=400></iframe>"),
    "/iframe-form": ("<title>IframeForm</title><input id=t value=''>"
                     "<script>document.getElementById('t').value="
                     "'iframe unsaved'</script>"),
    "/webaudio": ("<title>WebAudio</title>"
                  "<button id=b style='width:100%;height:600px'>"
                  "play</button><script>"
                  "document.getElementById('b').onclick=function(){"
                  "var c=new AudioContext();var o=c.createOscillator();"
                  "var g=c.createGain();g.gain.value=0.01;"
                  "o.connect(g);g.connect(c.destination);o.start();"
                  "c.resume().then(function(){fetch('/beacon?webaudio='"
                  "+c.state)})}</script>"),
    "/audio": ("<title>AudioSite</title>"
               "<audio id=a loop src=/tone.wav></audio>"
               "<button id=b style='width:100%;height:600px'>play</button>"
               "<script>var a=document.getElementById('a');"
               "function report(tag){fetch('/beacon?audio='+tag+','"
               "+(!a.paused)+','+a.muted+','+a.volume+','+a.readyState)}"
               "document.getElementById('b').onclick=function(){"
               "a.muted=false;a.volume=1;a.play().then(function(){"
               "setTimeout(function(){report('true')},1200)})"
               ".catch(function(e){report('err-'+e.name)})};"
               "setTimeout(function(){report('late')},9000)"
               "</script>"),
}


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _send(self, body, ctype):
        if isinstance(body, str):
            body = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        length = int(self.headers.get("Content-Length", 0))
        self.rfile.read(length)
        BEACONS.append("post-received")
        self._send("<!doctype html>" + PAGES["/posted"], "text/html")

    def do_GET(self):
        GETS.append(self.path)
        path = self.path.split("?")[0]
        if path == "/beacon":
            BEACONS.append(self.path.split("?", 1)[1])
            self._send("ok", "text/plain")
        elif path == "/slow":
            import time as _time
            _time.sleep(120)
            self._send("slow", "text/plain")
        elif path == "/tone.wav":
            self._send(TONE, "audio/wav")
        elif path in PAGES:
            body = PAGES[path].replace(
                "PORT", str(self.server.server_address[1]))
            self._send("<!doctype html>" + body, "text/html")
        else:
            self.send_response(404)
            self.end_headers()


def run_host(display, args, hold):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
               ONYX_PROFILE_DIR=PROFILE)
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800", "--lang=ar",
         "--profile-dir=" + PROFILE, "--hold-seconds=%d" % hold] + args,
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    lines = []
    th = threading.Thread(
        target=lambda: lines.extend(l.rstrip() for l in proc.stdout),
        daemon=True)
    th.start()
    try:
        proc.wait(timeout=hold + 40)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
    th.join(timeout=5)
    return "\n".join(lines)


def write_session(base, tabs):
    shutil.rmtree(PROFILE, ignore_errors=True)
    os.makedirs(PROFILE)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\n")
    with open(os.path.join(PROFILE, "session.txt"), "w") as f:
        f.write("onyx-session-v1\tclean=1\tactive=0\n")
        for path, title in tabs:
            f.write("%s%s\t%s\t0\t0\n" % (base, path, title))


def suspended_paths(out):
    # SUSPENDMEM: سطر التعليق يحمل browser=<id> بين
    # index والرابط؛ النمط يقبله اختياريًا فلا يعمى.
    return re.findall(r"TAB_SUSPENDED(?:_UNMEASURED)? index=\d+ "
                      r"(?:browser=\d+ )?"
                      r"http://127\.0\.0\.1:\d+(/[^ ?]*)", out)


def main():
    server = http.server.ThreadingHTTPServer(("0.0.0.0", 0), Handler)
    port = server.server_address[1]
    base = "http://127.0.0.1:%d" % port
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display = ":%d" % (150 + os.getpid() % 40)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1400x900x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    try:
        # نموذج: 3 تكرارات بعتبة 3ث (فشل المراجع 3/3).
        for rep in range(3):
            write_session(base, [("/plain", "Plain"), ("/form", "Form"),
                                 ("/plain?i=2", "Plain2")])
            out = run_host(display, ["--suspend-idle-seconds=3"], hold=18)
            paths = suspended_paths(out)
            check("form kept, plain suspended rep%d" % rep,
                  paths == ["/plain"] and "/form" not in paths,
                  "suspended=%s" % paths)
            check("form protection logged rep%d" % rep,
                  "TAB_SUSPEND_SKIPPED_PROTECTED" in out
                  and "reason=unsaved-form" in out
                  and "TAB_SUSPENDED_UNMEASURED" not in out,
                  out[-400:].replace("\n", " "))
        # REL-006: افتراضي select بلا selected صريح نظيف
        # ويُعلَّق، بينما تغييره الفعلي يبقى محميًا.
        for path, title, should_suspend in [
                ("/select-clean", "SelectClean", True),
                ("/select-explicit", "SelectExplicit", True),
                ("/select-changed", "SelectChanged", False),
                ("/select-multiple-changed",
                 "SelectMultipleChanged", False)]:
            write_session(base, [("/plain", "Plain"), (path, title),
                                 ("/plain?i=2", "Plain2")])
            out = run_host(display, ["--suspend-idle-seconds=3"], hold=18)
            paths = suspended_paths(out)
            check("REL-006 %s suspension=%s" % (path, should_suspend),
                  (path in paths) == should_suspend
                  and "/plain" in paths
                  and "TAB_SUSPENDED_UNMEASURED" not in out
                  and (should_suspend or
                       ("TAB_SUSPEND_SKIPPED_PROTECTED" in out
                        and "reason=unsaved-form" in out)),
                  "suspended=%s" % paths)
        # صوت مشغّل فعلًا: تكراران (فشل المراجع 2/2).
        for rep in range(2):
            write_session(base, [("/plain", "Plain"), ("/audio", "Audio"),
                                 ("/plain?i=2", "Plain2")])
            BEACONS.clear()
            out = run_host(display, ["--state=audible",
                                     "--suspend-idle-seconds=8"], hold=26)
            paths = suspended_paths(out)
            playing = [b for b in BEACONS
                       if b.startswith("audio=true,true,false,1,4") or
                       b.startswith("audio=late,true,false,1,4")]
            check("audio actually playing rep%d" % rep, bool(playing),
                  str(BEACONS))
            check("audible kept, plain suspended rep%d" % rep,
                  paths == ["/plain"] and "/audio" not in paths,
                  "suspended=%s" % paths)
            check("audio protection logged rep%d" % rep,
                  "TAB_SUSPEND_SKIPPED_PROTECTED" in out
                  and "reason=audible" in out
                  and "TAB_SUSPENDED_UNMEASURED" not in out,
                  out[-400:].replace("\n", " "))
        # TEAM11: عارض محجوب بنموذج غير محفوظ، احتجاز
        # 70ث يتجاوز مخرج غير المقاس السابق (45+15).
        write_session(base, [("/plain", "Plain"),
                             ("/blocked-form", "BlockedForm"),
                             ("/plain?i=2", "Plain2")])
        out = run_host(display, ["--suspend-idle-seconds=3"], hold=70)
        paths = suspended_paths(out)
        check("blocked unmeasured form kept, plain suspended",
              paths == ["/plain"] and "/blocked-form" not in paths
              and "TAB_SUSPENDED_UNMEASURED" not in out,
              "suspended=%s" % paths)
        # TABR-04/07: POST حالي لا يُعلَّق ولا جسم على قرص.
        write_session(base, [("/plain", "Plain"),
                             ("/post-form", "PostForm"),
                             ("/plain?i=2", "Plain2")])
        BEACONS.clear()
        out = run_host(display, ["--suspend-idle-seconds=3"], hold=20)
        paths = suspended_paths(out)
        session = ""
        try:
            with open(os.path.join(PROFILE, "session.txt")) as f:
                session = f.read()
        except Exception:
            pass
        check("POST tab kept, plain suspended",
              paths == ["/plain"] and "/posted" not in paths
              and "TAB_SUSPEND_SKIPPED_POST" in out
              and "post-received" in BEACONS,
              "suspended=%s beacons=%s" % (paths, BEACONS))
        check("POST body not on disk",
              "postbodysecret" not in session and "/posted" in session,
              session[:200])
        # TABR-03: contentEditable محرَّر ثم فقد التركيز.
        write_session(base, [("/plain", "Plain"),
                             ("/editable", "Editable"),
                             ("/plain?i=2", "Plain2")])
        out = run_host(display, ["--suspend-idle-seconds=3"], hold=18)
        paths = suspended_paths(out)
        check("contentEditable kept, plain suspended",
              paths == ["/plain"] and "/editable" not in paths,
              "suspended=%s" % paths)
        # TABR-03: نموذج داخل iframe عبر الأصل (127.0.0.2).
        write_session(base, [("/plain", "Plain"),
                             ("/iframe-host", "IframeHost"),
                             ("/plain?i=2", "Plain2")])
        out = run_host(display, ["--suspend-idle-seconds=3"], hold=22)
        paths = suspended_paths(out)
        check("cross-origin iframe form kept, plain suspended",
              paths == ["/plain"] and "/iframe-host" not in paths,
              "suspended=%s" % paths)
        # TABR-03: صوت WebAudio بلا عنصر media.
        write_session(base, [("/plain", "Plain"),
                             ("/webaudio", "WebAudio"),
                             ("/plain?i=2", "Plain2")])
        BEACONS.clear()
        out = run_host(display, ["--state=audible",
                                 "--suspend-idle-seconds=8"], hold=26)
        paths = suspended_paths(out)
        check("webaudio actually running",
              any(b.startswith("webaudio=running") for b in BEACONS),
              str(BEACONS))
        check("webaudio kept, plain suspended",
              paths == ["/plain"] and "/webaudio" not in paths,
              "suspended=%s" % paths)
        # REGR-03: بوابة DEFERRED_FETCH ممارَسة بسطر سجل.
        write_session(base, [("/plain", "Plain"),
                             ("/fetchgate", "FetchGate"),
                             ("/plain?i=2", "Plain2")])
        out = run_host(display, ["--suspend-idle-seconds=3"], hold=25)
        deferred = out.count("TAB_SUSPEND_DEFERRED_FETCH")
        check("fetch gate exercised with log line (REGR-03)",
              deferred >= 1,
              "deferred=%d tail=%s" % (deferred,
                                       out[-300:].replace("\n", " ")))
        # REGR-02: قرار مالك object غالب على timeout.
        # objects30 تبويب نشط: object في تبويب خامل
        # يُحمَّل كسولًا (7/30 فقط مقاسًا) فلا يقيس
        # قرار المالك؛ مجس المراجعة كان نشطًا.
        write_session(base, [("/objects30", "Objects30"),
                             ("/plain", "Plain"),
                             ("/plain?i=2", "Plain2")])
        # S900BR-05: مهلة إتمام أطول (45ث لا 18) بنفس
        # العتبة حرفيًا، وتمييز صريح في التفصيل بين
        # «الصفحة/الأجسام لم تُكمل التحميل» (قرارات
        # قليلة وtimeouts قليلة) و«timeout غالب»
        # (قرارات مكتملة أغلبها timeout) حتى لا يُقرأ
        # تذبذب التحميل انحسار مالك ولا العكس.
        BEACONS.clear()
        GETS.clear()
        out = run_host(display, ["--suspend-idle-seconds=60"], hold=45)
        owners = out.count("OBJECT_FETCH_OWNER")
        timeouts = out.count("OBJECT_FETCH_TIMEOUT")
        decisions = owners + timeouts
        object_gets = len({g for g in GETS if g.startswith("/plain?o=")})
        appended = "objects30-appended" in BEACONS
        # SUSPMR-01: البوابة على الادعاء نفسه لا أضعف منه:
        # بلا تعلّم مؤقّت كل object من الثلاثين يحسمه رد
        # المالك، فowners=30 وtimeouts=0؛ أي نقص يُحمِّر
        # ويُقرأ من التفصيل (كان >=20 و<=10).
        if owners >= 30 and timeouts == 0:
            verdict = "owner-all"
        elif timeouts > owners and decisions >= 20:
            verdict = "timeout-majority"
        else:
            verdict = "page-not-fully-loaded"
        check("object owner decision all 30 (SUSPMR-01)",
              owners >= 30 and timeouts == 0,
              "owners=%d timeouts=%d decisions=%d object_gets=%d "
              "appended=%s mains=%d verdict=%s loadavg=%s"
              % (owners, timeouts, decisions, object_gets,
                 appended, out.count("OBJECT_FETCH_MAIN"),
                 verdict, os.getloadavg()))
    finally:
        xvfb.terminate()
        server.shutdown()
        shutil.rmtree(PROFILE, ignore_errors=True)
    passed = sum(1 for _, ok in RESULTS if ok)
    print("suspend-protect: %d PASS / %d FAIL" %
          (passed, len(RESULTS) - passed))
    return 0 if passed == len(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
