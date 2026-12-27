#!/usr/bin/env python3
"""Local heavy pages + slow download + extension log sink for the
restart-policy Windows CI proof. Loopback only, no external network.
Heavy page: 80 MB Float64Array, unsaved-form input, optional audible
oscillator (autoplay allowed only via the POC extension hook)."""
import http.server, os, time
from urllib.parse import urlparse, parse_qs, unquote

LOG = os.path.join(os.path.dirname(os.path.abspath(__file__)), "ext.log")
TICKS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "ticks.log")
HEAVY = """<!doctype html><title>HEAVY-{n}</title><body style="font-family:sans-serif">
<h1>HEAVY TAB {n}</h1><p id=s>allocating</p><input id=f placeholder="draft">
<script>
const a = new Float64Array(10*1024*1024); // 80 MB
for (let i=0;i<a.length;i+=1024) a[i]=i;
window.__keep=a;
setInterval(()=>{{fetch('/tick?n={n}').catch(()=>{{}});}},1000);
document.getElementById('s').textContent='allocated 80MB tab {n}';
if (new URLSearchParams(location.search).get('audible')) {{
  const ctx=new AudioContext(); const o=ctx.createOscillator();
  const g=ctx.createGain(); g.gain.value=0.01;
  o.connect(g).connect(ctx.destination); o.start();
  document.getElementById('s').textContent+=' audio-on';
}}
</script></body>"""

class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path.startswith("/heavy"):
            n = parse_qs(urlparse(self.path).query).get("n", ["?"])[0]
            body = HEAVY.format(n=n).encode()
            self.send_response(200); self.send_header("Content-Type", "text/html")
            self.send_header("Content-Length", str(len(body))); self.end_headers()
            self.wfile.write(body)
        elif self.path.startswith("/slow-download"):
            # Drip-feed ~60s so the download stays in_progress.
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Disposition", "attachment; filename=slow.bin")
            self.send_header("Content-Length", str(60 * 65536))
            self.end_headers()
            try:
                for _ in range(60):
                    self.wfile.write(b"x" * 65536); self.wfile.flush()
                    time.sleep(1)
            except Exception:
                pass
        elif self.path.startswith("/tick"):
            n = parse_qs(urlparse(self.path).query).get("n", ["?"])[0]
            with open(TICKS, "a") as f:
                f.write(f"{time.time():.3f} TICK n={n}\n")
            body = b"ok"
            self.send_response(200); self.send_header("Content-Length", "2"); self.end_headers()
            self.wfile.write(body)
        elif self.path.startswith("/log"):
            m = unquote(parse_qs(urlparse(self.path).query).get("m", [""])[0])
            with open(LOG, "a") as f:
                f.write(f"{time.time():.3f} {m}\n")
            print(m, flush=True)
            self.send_response(200); self.send_header("Content-Length", "2"); self.end_headers()
            self.wfile.write(b"ok")
        else:
            self.send_response(404); self.end_headers()
    def log_message(self, *a):
        pass

if __name__ == "__main__":
    open(LOG, "w").close()
    open(TICKS, "w").close()
    print("HEAVY_SERVER_READY 127.0.0.1:8931", flush=True)
    http.server.ThreadingHTTPServer(("127.0.0.1", 8931), H).serve_forever()
