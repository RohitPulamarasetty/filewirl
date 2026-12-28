#!/usr/bin/env python3
"""The published old version, untouched, updates itself to a release that is not public yet.

    test-published-update.py --old INSTALLER --assets FOLDER --from 1.0.0 --to 1.1.0

Only for a throwaway machine: this machine alone answers for github.com with the
files of the draft. The app, its address, its key and its checks are the real ones.
"""
import argparse, base64, json, os, platform, re, shutil, socket, sqlite3, ssl, struct, subprocess, sys, threading, time, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

WIN, MAC = os.name == "nt", sys.platform == "darwin"
ID = "io.github.rohitpulamarasetty.filewirl.studio.dev"
REPO = "/RohitPulamarasetty/filewirl"
HOME = Path.home()
WANT = {"filewirl-update-mode": "auto", "filewirl-welcomed-v1": "yes"}
a = argparse.ArgumentParser(); a.add_argument("--old", type=Path); a.add_argument("--assets", type=Path); a.add_argument("--from", dest="old_version"); a.add_argument("--to"); a.add_argument("--work", type=Path)
a = a.parse_args(); a.old = a.old.resolve(); a.assets = a.assets.resolve(); W = a.work.resolve(); W.mkdir(parents=True, exist_ok=True)
asked = []
if WIN:
    DATA = Path(os.environ["APPDATA"]) / ID; APP = Path(os.environ["LOCALAPPDATA"]) / "Filewirl Studio" / "filewirl-studio.exe"
elif MAC:
    DATA = HOME / "Library/Application Support" / ID; OUTER = Path("/Applications/Filewirl.app"); APP = OUTER / "Contents/Resources/Filewirl Studio.app"
else:
    DATA = HOME / ".local/share" / ID; APP = HOME / "Applications/Filewirl.AppImage"

def run(*c, **k): return subprocess.run([str(x) for x in c], check=k.pop("check", True), text=True, capture_output=True, **k)
def say(*x): print(time.strftime("%H:%M:%S"), *x, flush=True)
def until(what, test, seconds):
    end = time.time() + seconds
    while time.time() < end:
        got = test()
        if got: return got
        time.sleep(1)
    raise SystemExit(f"FAILED: {what} did not happen in {seconds} s\nasked: {asked}\nupdates: {listing()}")
def listing(): return [str(p.relative_to(DATA)) for p in (DATA / "updates").glob("**/*")][:12] if (DATA / "updates").exists() else []

class Github(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def log_message(self, *x): pass
    def do_GET(self):
        path = self.path.split("?")[0]; asked.append(f"{self.headers['Host']}{self.path}")
        if path == f"/repos{REPO}/releases":
            names = [p for p in a.assets.iterdir() if p.is_file()]
            body = json.dumps([{"tag_name": f"v{v}", "name": f"Filewirl {v}", "draft": False, "prerelease": False, "published_at": d, "body": "", "html_url": f"https://github.com{REPO}/releases/tag/v{v}",
                "assets": [{"name": p.name, "size": p.stat().st_size, "browser_download_url": f"https://github.com{REPO}/releases/download/v{v}/{p.name}"} for p in names] if v == a.to else []}
                for v, d in ((a.to, "2026-12-28T00:00:00Z"), (a.old_version, "2026-12-25T00:00:00Z"))]).encode()
            return self.give(body, 0, len(body))
        file = a.assets / path.rsplit("/", 1)[-1]
        if path.startswith(f"{REPO}/releases/download/v{a.to}/") and file.is_file():
            size = file.stat().st_size; start = int(re.match(r"bytes=(\d+)-", self.headers.get("Range") or "bytes=0-")[1])
            if start >= size: self.send_response(416); self.send_header("Content-Length", "0"); return self.end_headers()
            return self.give(file.open("rb"), start, size)
        self.send_response(404); self.send_header("Content-Length", "0"); self.end_headers()
    def give(self, body, start, size):
        self.send_response(206 if start else 200); self.send_header("Content-Length", str(size - start))
        if start: self.send_header("Content-Range", f"bytes {start}-{size-1}/{size}")
        self.end_headers()
        if isinstance(body, bytes): self.wfile.write(body)
        else: body.seek(start); shutil.copyfileobj(body, self.wfile, 1 << 20)

def github():
    ca, key, csr, crt = (W / n for n in ("ca.pem", "k.pem", "r.csr", "c.pem"))
    # Its own settings file: some openssl versions add the authority entry themselves, and twice is invalid.
    (W / "ca.cnf").write_text("[req]\ndistinguished_name=dn\nx509_extensions=ca\nprompt=no\n[dn]\nCN=Update test\n[ca]\nbasicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign,cRLSign\nsubjectKeyIdentifier=hash\n")
    run("openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-keyout", W / "cak.pem", "-out", ca, "-config", W / "ca.cnf")
    run("openssl", "req", "-newkey", "rsa:2048", "-nodes", "-keyout", key, "-out", csr, "-subj", "/CN=github.com")
    (W / "ext").write_text("subjectAltName=DNS:github.com,DNS:api.github.com\nbasicConstraints=CA:FALSE\nextendedKeyUsage=serverAuth\nkeyUsage=digitalSignature,keyEncipherment\n" + ("crlDistributionPoints=URI:http://127.0.0.1:8088/ca.crl\n" if WIN else ""))
    if WIN:
        # Windows asks whether a certificate was withdrawn; this authority answers with an empty list.
        (W / "index.txt").write_text("")
        (W / "crl.cnf").write_text(f"[ca]\ndefault_ca=c\n[c]\ndatabase={(W / 'index.txt').as_posix()}\ndefault_md=sha256\ndefault_crl_days=2\n")
        run("openssl", "ca", "-gencrl", "-config", W / "crl.cnf", "-cert", ca, "-keyfile", W / "cak.pem", "-out", W / "crl.pem")
        run("openssl", "crl", "-in", W / "crl.pem", "-outform", "DER", "-out", W / "ca.crl"); crl = (W / "ca.crl").read_bytes()
        class List(BaseHTTPRequestHandler):
            def log_message(self, *x): pass
            def do_GET(self): self.send_response(200); self.send_header("Content-Type", "application/pkix-crl"); self.send_header("Content-Length", str(len(crl))); self.end_headers(); self.wfile.write(crl)
        threading.Thread(target=ThreadingHTTPServer(("127.0.0.1", 8088), List).serve_forever, daemon=True).start()
    run("openssl", "x509", "-req", "-in", csr, "-CA", ca, "-CAkey", W / "cak.pem", "-CAcreateserial", "-days", "2", "-extfile", W / "ext", "-out", crt)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); context.load_cert_chain(crt, key)
    server = ThreadingHTTPServer(("127.0.0.1", 0 if not WIN else 443), Github); server.socket = context.wrap_socket(server.socket, server_side=True)
    threading.Thread(target=server.serve_forever, daemon=True).start(); port = server.server_address[1]
    line = "127.0.0.1 github.com api.github.com\n"
    if WIN:
        run("certutil", "-addstore", "-f", "Root", ca)
        with open(r"C:\Windows\System32\drivers\etc\hosts", "a") as f: f.write("\n" + line)
        run("ipconfig", "/flushdns")
    else:
        subprocess.run(["sudo", "tee", "-a", "/etc/hosts"], input=line, text=True, check=True, stdout=subprocess.DEVNULL)
        if MAC:
            print(run("sudo", "security", "add-trusted-cert", "-d", "-r", "trustRoot", "-k", "/Library/Keychains/System.keychain", ca, check=False).stderr)
            subprocess.run(["sudo", "tee", "-a", "/etc/ssl/cert.pem"], input=ca.read_text(), text=True, stdout=subprocess.DEVNULL)
            os.environ["CURL_CA_BUNDLE"] = str(ca)
        else: run("sudo", "cp", ca, "/usr/local/share/ca-certificates/update-test.crt"); run("sudo", "update-ca-certificates")
        # Port 443 belongs to root; pass it on to this process.
        relay = "import socket,threading,sys\ns=socket.create_server(('127.0.0.1',443))\ndef p(a,b):\n  try:\n    while (d:=a.recv(65536)): b.sendall(d)\n  except OSError: pass\n  finally:\n    try: b.shutdown(1)\n    except OSError: pass\nwhile 1:\n  c,_=s.accept(); d=socket.create_connection(('127.0.0.1',int(sys.argv[1])))\n  for x in((c,d),(d,c)): threading.Thread(target=p,args=x,daemon=True).start()\n"
        subprocess.Popen(["sudo", sys.executable, "-c", relay, str(port)])
        time.sleep(2)
    curl = r"C:\Windows\System32\curl.exe" if WIN else "/usr/bin/curl"
    got = run(curl, "--silent", "--show-error", "--fail", f"https://api.github.com/repos{REPO}/releases", check=False)
    if f"v{a.to}" not in got.stdout:
        say("curl:", got.returncode, got.stderr)
        for c in () if WIN else (["dscacheutil", "-q", "host", "-a", "name", "api.github.com"], ["tail", "-3", "/etc/hosts"], [curl, "-v", "https://api.github.com/"], [curl, "-v", "--cacert", str(ca), "https://api.github.com/"], [curl, "-V"], ["openssl", "x509", "-in", str(ca), "-noout", "-text"], ["ls", "-l", "/etc/ssl/"]):
            r = run(*c, check=False); print("$", c[:3], r.stdout[-1500:], r.stderr[-1800:], flush=True)
        raise SystemExit(f"FAILED to stand in for github.com: {got.stderr}")
    say("this machine answers for github.com"); asked.clear()

def install():
    if WIN: run(a.old, "/S"); until("the install", APP.exists, 90)
    elif MAC:
        out = run("hdiutil", "attach", "-nobrowse", "-readonly", a.old).stdout; at = re.search(r"/Volumes/.*", out)[0]
        run("ditto", next(Path(at).glob("*.app")), OUTER); run("hdiutil", "detach", at, check=False)
    else: APP.parent.mkdir(exist_ok=True); shutil.copyfile(a.old, APP); APP.chmod(0o755)
def version():
    if WIN:
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Filewirl Studio") as k: return winreg.QueryValueEx(k, "DisplayVersion")[0]
    if MAC:
        try: return run("plutil", "-extract", "CFBundleShortVersionString", "raw", APP / "Contents/Info.plist").stdout.strip()
        except subprocess.CalledProcessError: return "missing"
    if not APP.exists(): return "missing"
    new = next(a.assets.glob("*.AppImage"), None); same = lambda x: x.stat().st_size == APP.stat().st_size and x.read_bytes() == APP.read_bytes()
    return a.old_version if same(a.old) else a.to if new and same(new) else "unknown"
def running():
    if WIN: return "filewirl-studio.exe" in run("tasklist", "/FI", "IMAGENAME eq filewirl-studio.exe").stdout
    return run("pgrep", "-f", "MacOS/filewirl-studio" if MAC else "filewirl-studio", check=False).returncode == 0
seen = []
def look():
    if len(seen) < 3:
        seen.append(1); time.sleep(8); print("answer:", mac("a.isFinishedLaunching, a.isHidden, a.bundleURL!"), run("pgrep", "-fl", "filewirl", check=False).stdout, flush=True)
        run("screencapture", "-x", W / f"start-{len(seen)}.png", check=False)
        pid = run("pgrep", "-f", "MacOS/filewirl-studio", check=False).stdout.split()[0]
        if len(seen) == 2: print(run("sample", pid, "2", check=False).stdout[:9000], flush=True); print(run("log", "show", "--last", "1m", "--predicate", f"processID == {pid}", check=False).stdout[-3500:], flush=True)
    return False
def start():
    if MAC: run("open", "-n", *(["--env", f"CURL_CA_BUNDLE={os.environ['CURL_CA_BUNDLE']}"] if "CURL_CA_BUNDLE" in os.environ else []), APP)
    else: subprocess.Popen([str(APP)], stdout=open(W / "app.log", "ab"), stderr=subprocess.STDOUT)
    until("the start", running, 60)
    if MAC: until("the end of the launch", lambda: mac("a.isFinishedLaunching") == ["true"] or look(), 60)
    time.sleep(12)
def mac(what): return run("swift", "-e", f'import AppKit; for a in NSRunningApplication.runningApplications(withBundleIdentifier: "{ID}") {{ print({what}) }}').stdout.split()
def close():
    """Closed as a person does it: the window's close button, or Quit on the Mac."""
    if WIN: time.sleep(8); run("taskkill", "/F", "/T", "/IM", "filewirl-studio.exe", check=False)  # closing only hides it beside the clock
    elif MAC: say("quit:", mac("a.terminate()"))
    else: run("wmctrl", "-c", "Filewirl Studio")
    try: until("closing", lambda: not running(), 60)
    except SystemExit:
        if MAC: run("screencapture", "-x", W / "stuck.png", check=False); print(run("ps", "aux", check=False).stdout[-6000:]); say(mac("a.isFinishedLaunching, a.isTerminated, a.activationPolicy.rawValue"))
        raise
def choose():
    """What choosing "Download automatically" writes. Windows: in the page itself."""
    if WIN: return
    if MAC: files = list((HOME / "Library/WebKit" / ID).glob("**/localstorage.sqlite3"))
    else: files = [*DATA.glob("**/*.localstorage"), *DATA.glob("**/localstorage.sqlite3")]
    say("its settings:", files)
    assert files, [str(p) for d in (HOME / ".local/share", HOME / ".cache") for p in d.glob("**/*") if "filewirl" in str(p)][:60]
    for f in files:
        db = sqlite3.connect(f)
        for k, v in WANT.items(): db.execute("INSERT OR REPLACE INTO ItemTable(key,value) VALUES(?,?)", (k, v.encode("utf-16-le")))
        db.commit(); db.close()
def in_page(script):
    pages = json.load(urllib.request.urlopen("http://127.0.0.1:9333/json")); page = next(p for p in pages if p["type"] == "page" and "wirl" not in p["url"])
    host = page["webSocketDebuggerUrl"].split("/", 3); s = socket.create_connection(("127.0.0.1", 9333))
    s.sendall(f"GET /{host[3]} HTTP/1.1\r\nHost: 127.0.0.1:9333\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {base64.b64encode(os.urandom(16)).decode()}\r\nSec-WebSocket-Version: 13\r\n\r\n".encode()); s.recv(4096)
    body = json.dumps({"id": 1, "method": "Runtime.evaluate", "params": {"expression": script, "returnByValue": True}}).encode(); mask = os.urandom(4)
    s.sendall(b"\x81" + (bytes([0x80 | len(body)]) if len(body) < 126 else b"\xfe" + struct.pack(">H", len(body))) + mask + bytes(c ^ mask[i % 4] for i, c in enumerate(body))); say("page:", s.recv(65536)[2:700]); s.close()

if WIN:
    import winreg
    POLICY = r"Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
    for root in (winreg.HKEY_CURRENT_USER, winreg.HKEY_LOCAL_MACHINE):
        with winreg.CreateKey(root, POLICY) as k: winreg.SetValueEx(k, APP.name, 0, winreg.REG_SZ, "--remote-debugging-port=9333 --remote-allow-origins=*")
install(); assert version() == a.old_version, version(); say("installed the published", version())
start(); say("started once")
close(); choose(); (DATA).mkdir(parents=True, exist_ok=True); (DATA / "kept.txt").write_text("mine")
github(); start()
if WIN:
    # Chosen in the running app: a forced end loses what WebView2 has not written yet.
    in_page("; ".join(f"localStorage.setItem({json.dumps(k)},{json.dumps(v)})" for k, v in WANT.items()) + "; location.reload()"); time.sleep(6)
    in_page("JSON.stringify(localStorage)")
    in_page("document.body.innerText.slice(0,150)")
if WIN and not asked:
    time.sleep(20); say("asked", asked)
    for name in ("Settings", "Updates"):
        in_page(f"(b=>b?(b.click(),'pressed'):'not there')([...document.querySelectorAll('button,a,[role=tab]')].find(b=>b.offsetParent&&(b.innerText||'').trim().startsWith({json.dumps(name)})))"); time.sleep(2)
    in_page("(document.querySelector('.update-mode')?.closest('section,main')||document.body).innerText.slice(0,600)")
until("the check", lambda: any("/repos/" in x for x in asked), 60); say("it asked for releases")
until("the download", lambda: sum("/download/" in x for x in asked) >= 2, 90); say("it fetched", [x for x in asked if "/download/" in x])
until("the checked update", lambda: any(p.name == "staged.json" or "ready" in p.name for p in (DATA / "updates").glob("**/*")) or None, 120); time.sleep(5); say("ready:", listing())
assert version() == a.old_version, "it replaced itself while running"
if WIN:
    # The button a person presses; the app then installs and starts again by itself.
    press = lambda name: in_page(f"(b=>b?(b.click(),'pressed'):'not there')([...document.querySelectorAll('button,a,[role=tab]')].find(b=>b.offsetParent&&(b.innerText||'').trim().startsWith({json.dumps(name)})))")
    for name in ("Settings", "Updates", "Restart to update"): press(name); time.sleep(3)
else: close()
say("closed"); until("the new version", lambda: version() == a.to, 180); say("now installed:", version())
if MAC: run("codesign", "--verify", "--deep", "--strict", OUTER)
if WIN: until("the restart", running, 90); time.sleep(10); close()
elif running(): close()
asked.clear(); start(); assert running(); say("the new version runs"); time.sleep(5)
assert version() == a.to and (DATA / "kept.txt").read_text() == "mine"; close()
print(f"PASSED: the published {a.old_version} found, checked and installed {a.to} by itself on {platform.platform()}")
