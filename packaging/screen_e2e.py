"""屏幕读题 end to end: a made-up exam page in a real browser, a debug Lumi with its own data
folder, the real hotkey. Checks what the page received when it was submitted.

    python packaging/screen_e2e.py <lumi> <out dir> [--paged] [--partial] [--blocks] [--picture]

Windows: Edge with a throwaway profile. Linux (CI): Chrome or Chromium with renderer
accessibility, in an X server with an AT-SPI bus (see ci_screen.sh); the hotkey through xdotool.
Everything temporary is removed at the end; the browser and Lumi are the ones started here.
"""
import argparse
import http.server
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
PAGES = os.path.join(HERE, "..", "rust", "crates", "xxt-core", "tests", "fixtures", "screen")
ANSWERS = {"水的化学式": "H2O", "地球绕太阳": "一年", "哺乳动物": "鲸#蝙蝠", "月球是恒星": "错", "中国的首都": "北京#上海"}
EXPECTED = {"q1": "A", "q2": "B", "q3": "AC", "q4": "false", "q5a": "北京", "q5b": "上海"}
# blocks.html; two questions share their words, and the options tell them apart
BLOCK_ANSWERS = {"京剧形成": "徽班进京", "哺乳动物": "鲸#蝙蝠", "月球是恒星": "错", "说法正确": "", "中国的首都": "北京",
                 "长江流入": "东#渤", "四个季节": "春、夏、秋、冬"}
BLOCK_EXPECTED = {"1": "A", "2": "AC", "3": "B", "4": "B", "5": "A", "6": "北京", "7": "东#渤", "8": "春、夏、秋、冬"}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("lumi")
    ap.add_argument("out")
    ap.add_argument("--paged", action="store_true", help="one question per page with 下一题")
    ap.add_argument("--partial", action="store_true", help="answers for 2 of 5: fills, must not submit")
    ap.add_argument("--blocks", action="store_true", help="plain blocks without roles, every question a page of its own that is loaded")
    ap.add_argument("--picture", action="store_true", help="--blocks, hidden from accessibility: read from its picture (Windows), not handed in")
    args = ap.parse_args()
    blocks = args.blocks or args.picture
    os.makedirs(args.out, exist_ok=True)
    name = "blocks.html" if blocks else "exam.html"
    page = open(os.path.join(PAGES, name), "rb").read()
    answers = BLOCK_ANSWERS if blocks else dict(list(ANSWERS.items())[:2]) if args.partial else ANSWERS
    submitted, asked, state = [], [], [{}]
    # what the page itself saw: every click with its place and target, every change of the answers
    seen, began = [], time.time()
    head, tail = page.rsplit(b"</body>", 1)
    page = head + b"""<script>addEventListener('mousedown', e => fetch('/seen', { method: 'POST', keepalive: true,
      body: JSON.stringify([location.search, e.clientX, e.clientY, (e.target.innerText || e.target.tagName).slice(0, 20)]) }), true);</script></body>""" + tail
    opened = threading.Event()

    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def send(self, body, ctype):
            self.send_response(200)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            self.send(page, "text/html; charset=utf-8")
            if self.path.startswith("/" + name):
                opened.set()

        def do_POST(self):
            body = self.rfile.read(int(self.headers.get("Content-Length", 0))).decode()
            if self.path.startswith("/submit"):
                submitted.append(json.loads(body))
                return self.send(b"{}", "application/json")
            if self.path.startswith("/seen"):
                seen.append([round(time.time() - began, 2)] + json.loads(body))
                return self.send(b"{}", "application/json")
            if self.path.startswith("/state"):
                state[0] = json.loads(body)
                seen.append([round(time.time() - began, 2), "answers", body])
                return self.send(b"{}", "application/json")
            q = json.loads(body).get("question", "")
            asked.append(q)
            best = next((a.split("#") for k, a in answers.items() if k in q), [])
            if "说法正确" in q:
                best = ["地球绕着太阳转" if "个月" in body or "\\u4e2a\\u6708" in body else "水往低处流"]
            self.send(json.dumps({"answer": {"bestAnswer": best}}).encode(), "application/json")

    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = srv.server_address[1]
    # this run's window has a title of its own (another run's window may still be closing)
    title = f"模拟考试 {port}"
    page = page.replace("<title>模拟考试（屏幕读题测试页）</title>".encode(), f"<title>{title}</title>".encode())
    threading.Thread(target=srv.serve_forever, daemon=True).start()

    tmp = tempfile.mkdtemp(prefix="lumi-screen-")
    env = dict(os.environ, CHAOXING_DESKTOP_SETTINGS_ORG="LumiScreenTest", XXTPLUS_TELEMETRY_URL="off",
               XXTPLUS_HOTFIX="off", XXTPLUS_NO_KEYRING="1", XXTPLUS_CORE_LOG="1")
    if os.name == "nt":
        env.update(APPDATA=os.path.join(tmp, "roaming"), LOCALAPPDATA=os.path.join(tmp, "local"),
                   XXTPLUS_WINDOW_POS="20000,20000")
        data = os.path.join(tmp, "roaming", "Lumi")
    else:
        env.update(HOME=tmp, XDG_DATA_HOME=os.path.join(tmp, "data"), XDG_CONFIG_HOME=os.path.join(tmp, "config"))
        data = os.path.join(tmp, "data", "Lumi")
    os.makedirs(data, exist_ok=True)
    with open(os.path.join(data, "config.ini"), "w", encoding="utf-8") as f:
        f.write(f"""[common]
telemetry = false
hot_update = false
[tiku]
provider = TikuAdapter
url = http://127.0.0.1:{port}/adapter
cover_rate = 0.8
check_llm_connection = false
[screen]
enabled = true
auto_fill = true
auto_submit = true
hotkey = Ctrl+Alt+Q
[notification]
provider =
""")
    procs = []
    try:
        procs.append(subprocess.Popen([args.lumi], env=env))
        time.sleep(8)
        if procs[0].poll() is not None:
            # a second Lumi hands over to the one already running and exits (a test Lumi left behind)
            return fail("Lumi exited at once: is another test Lumi still running?")
        url = f"http://127.0.0.1:{port}/{name}" + ("?page=1" if args.paged else "?mute=1" if args.picture else "")
        flags = [f"--user-data-dir={os.path.join(tmp, 'browser')}", "--no-first-run", "--no-default-browser-check",
                 "--disable-sync", "--window-size=900,900", "--window-position=40,40", f"--app={url}"]
        if os.name == "nt":
            browser = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
        else:
            browser = next(b for b in ("google-chrome", "chromium", "chromium-browser") if shutil.which(b))  # Linux: PATH only
            flags += ["--force-renderer-accessibility", "--no-sandbox", "--password-store=basic"]
        procs.append(subprocess.Popen([browser] + flags, env=dict(os.environ)))
        # a browser's first start on a CI machine can take longer than the 10 s the page needs to show
        if not opened.wait(90):
            return fail("the browser did not open the page")
        time.sleep(10)
        front = hotkey(title)
        started = time.time()
        while time.time() < started + 90 and not submitted and not (args.picture and len(state[0]) == len(BLOCK_EXPECTED)):
            time.sleep(0.2)
        took = round(time.time() - started, 1)
        time.sleep(4)  # a second submit would show up here
        try:
            log = open(os.path.join(data, "gui.log"), encoding="utf-8").read()
        except OSError:
            log = ""
        # what the task core noted (which question, why it was not filled)
        core = ""
        for folder, _, files in os.walk(data):
            for name_ in sorted(f for f in files if f.endswith(".log") and f != "gui.log"):
                core += open(os.path.join(folder, name_), encoding="utf-8", errors="replace").read()[-6000:]
        result = {"seen": seen, "core_log": core, "front": front, "asked": asked, "submitted": submitted, "state": state[0], "seconds": took, "gui_log": log[-2000:]}
        with open(os.path.join(args.out, "screen-e2e%s%s%s-%d.json" % ("-paged" if args.paged else "", "-partial" if args.partial else "", "-picture" if args.picture else "-blocks" if blocks else "", time.time())),
                  "w", encoding="utf-8") as f:
            json.dump(result, f, ensure_ascii=False, indent=1)
        print(json.dumps(result, ensure_ascii=False, indent=1))
        expected = BLOCK_EXPECTED if blocks else EXPECTED
        if args.picture:
            if submitted:
                return fail("handed in what was only clicked on a picture")
            return ok() if state[0] == expected else fail(f"wrong answers: {state[0]}")
        if len(asked) != (len(expected) if blocks else 5):
            return fail(f"asked {len(asked)} questions, expected {len(expected) if blocks else 5}")
        if args.partial:
            return fail("submitted with 2 of 5 answers") if submitted else ok()
        if len(submitted) != 1:
            return fail(f"submitted {len(submitted)} times, expected once")
        if submitted[0] != expected:
            return fail(f"wrong answers: {submitted[0]}")
        return ok()
    finally:
        for p in reversed(procs):
            p.terminate()
            try:
                p.wait(10)
            except subprocess.TimeoutExpired:
                p.kill()
        # the browser launcher hands over to processes of its own: end the ones on this profile
        close_browser(os.path.join(tmp, "browser"))
        time.sleep(2)
        shutil.rmtree(tmp, ignore_errors=True)
        srv.shutdown()


def close_browser(profile):
    if os.name == "nt":
        script = ("Get-CimInstance Win32_Process -Filter \"Name='msedge.exe'\" | "
                  f"Where-Object {{ $_.CommandLine -like '*{profile}*' }} | "
                  "ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }")
        ps = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32", "WindowsPowerShell", "v1.0", "powershell.exe")
        subprocess.run([ps, "-NoProfile", "-Command", script], check=False)
    else:
        subprocess.run(["pkill", "-f", profile], check=False)  # Linux: PATH only


def hotkey(title):
    """Press the hotkey; returns the title of the window in front (Windows) for the record."""
    if os.name == "nt":
        import ctypes
        user32 = ctypes.windll.user32
        # the exam page in front (another program may have taken the focus meanwhile)
        page = user32.FindWindowW(None, title)
        if page:
            user32.keybd_event(0x12, 0, 0, 0)  # an Alt tap lets SetForegroundWindow through
            user32.keybd_event(0x12, 0, 2, 0)
            user32.SetForegroundWindow(page)
            time.sleep(0.5)
        front = ctypes.create_unicode_buffer(256)
        user32.GetWindowTextW(user32.GetForegroundWindow(), front, 256)
        for vk in (0x11, 0x12, 0x51):  # Ctrl, Alt, Q
            user32.keybd_event(vk, 0, 0, 0)
        time.sleep(0.05)
        for vk in (0x51, 0x12, 0x11):
            user32.keybd_event(vk, 0, 2, 0)
        return front.value
    subprocess.run(["xdotool", "key", "ctrl+alt+q"], check=True)  # Linux: PATH only
    return ""


def ok():
    print("screen e2e ok")
    return 0


def fail(msg):
    print("FAILED:", msg, file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
