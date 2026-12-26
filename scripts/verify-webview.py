"""Verify a real interactive child with a loopback page. No external accounts."""
import http.server
import os
import pathlib
import subprocess
import sys
import tempfile
import threading
import time

ready = threading.Event()

class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type","text/html")
        self.end_headers()
        if self.path == "/":
            self.wfile.write(b"""<input id="field"><script>
            document.getElementById("field").value="imhotep";
            setTimeout(()=>fetch("/ready?"+document.getElementById("field").value),200)
            </script>""")
        if self.path == "/ready?imhotep":
            ready.set()

with tempfile.TemporaryDirectory() as data, http.server.ThreadingHTTPServer(("127.0.0.1",0),Page) as httpd:
    threading.Thread(target=httpd.serve_forever,daemon=True).start()
    url = "http://127.0.0.1:%d/" % httpd.server_port
    if sys.platform == "win32" and os.environ.get("IMHOTEP_CHECK_CANVAS"):
        with tempfile.TemporaryDirectory() as empty:
            design = pathlib.Path(empty) / "test.html"
            design.write_text("<main>Imhotep</main>")
            probe = subprocess.Popen([sys.argv[1],"--data-dir",empty,"--open",str(design)])
            try:
                status = probe.wait(timeout=15)
                raise RuntimeError(f"Canvas sem navegador encerrou com {status:#x}")
            except subprocess.TimeoutExpired:
                print("Canvas sem navegador OK", flush=True)
            finally:
                probe.terminate()
                probe.wait(timeout=15)
    editor = subprocess.Popen([sys.argv[1],"--data-dir",data,"--web",url])
    try:
        for _ in range(60):
            if ready.wait(0.5):
                break
            if editor.poll() is not None:
                raise RuntimeError(f"Editor encerrado com código {editor.returncode:#x}")
        assert ready.is_set(),"Sem JavaScript na WebView"
        if sys.platform.startswith("linux"):
            import re
            windows=subprocess.check_output(["xwininfo","-root","-tree"],text=True)
            print(windows)
            child=next(line for line in windows.splitlines() if '"Imhotep WebKit"' in line)
            xid=child.split()[0]
            details=subprocess.check_output(["xwininfo","-tree","-id",xid],text=True)
            assert re.search(r'Parent window id:.*Imhotep',details),details
        print("WebView integrada OK")
    finally:
        httpd.shutdown()
        editor.terminate()
        editor.wait(timeout=15)
