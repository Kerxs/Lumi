"""The Linux and macOS window running the made-up course, recorded on a GitHub machine for the
all-platforms video (.github/workflows/promo.yml; this computer has neither system).

  python ci_footage.py <promo build of xxt-desktop> <ffmpeg> <output folder> <linux|macos>

Writes <name>.mp4 + .json (light), <name>-dark.mp4 + .json and, on macOS, desktop.png. Same control
channel as record.py (rust/crates/xxt-desktop/src/promo.rs), which is Windows-only for its isolation
(registry). Everything runs in a temporary home; the video preview needs a web view the recorder
cannot capture here, so the window shows the answers.
"""
from __future__ import annotations

import configparser
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ORG = "LumiPromo"
ONBOARDING_VERSION = "7"                # xxt-desktop/src/app.rs


def prepare(home: Path, theme: str) -> None:
    values = {"telemetry/asked": "true", "ui/theme": theme, "ui/previewMode": "single", "ui/splash": "false",
              "ui/closeAction": "quit", "ui/trayHintShown": "true", "update/autoCheck": "false",
              "window/width": "1440", "window/height": "900", "window/maximized": "false",
              "onboarding/done": "true", "onboarding/version": ONBOARDING_VERSION, "onboarding/disclaimerVersion": "1"}
    prefs = home / "config" / ORG / "prefs.json"
    prefs.parent.mkdir(parents=True)
    # xxt-desktop/src/prefs.rs: "registry path/value name" -> text
    prefs.write_text(json.dumps({rf"Software\{ORG}\Lumi" + "\\" + k: v for k, v in values.items()}), encoding="utf-8")
    cfg = configparser.ConfigParser(interpolation=None)
    cfg.read(ROOT / "config_template.ini", encoding="utf-8")
    for section, key, value in [("common", "course_list", ""), ("common", "username", "13800000000"),
                                ("common", "password", "promo-demo-only"), ("tiku", "provider", "AI"),
                                ("tiku", "endpoint", "https://api.deepseek.com/v1"),
                                ("tiku", "key", "sk-promo-demo-only"), ("tiku", "model", "deepseek-chat")]:
        cfg.set(section, key, value)
    for data in (home / "data" / "Lumi", home / "Library" / "Application Support" / "Lumi"):
        data.mkdir(parents=True)
        with open(data / "config.ini", "w", encoding="utf-8") as f:
            cfg.write(f)


class Window:
    def __init__(self, exe: str, env: dict) -> None:
        self.proc = subprocess.Popen([exe], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env, text=True,
                                     encoding="utf-8")
        for _ in range(150):
            time.sleep(0.2)
            if self.cmd("size", check=False).startswith("ok"):
                break
        print("window", self.cmd("size"), flush=True)

    def cmd(self, line: str, check: bool = True) -> str:
        self.proc.stdin.write(line + "\n")
        self.proc.stdin.flush()
        while True:
            out = self.proc.stdout.readline()
            if not out:
                raise RuntimeError("the window has quit")
            if out.startswith(("ok", "err")):
                if check and out.startswith("err"):
                    raise RuntimeError(f"{line}: {out}")
                return out[2:].strip() if check else out

    def press(self, text: str, top: float = 1e9, dur: float = 0.8) -> None:
        end = time.time() + 10
        while True:
            hits = [r for r in json.loads(self.cmd("find " + text)) if r[1] < top]
            if hits:
                break
            if time.time() > end:
                raise RuntimeError(f"not found: {text}; on screen: {[p[0][:24] for p in json.loads(self.cmd('probe'))]}")
            time.sleep(0.2)
        x, y, w, h = hits[0]
        self.cmd(f"glide {x + w / 2:.1f} {y + h / 2:.1f} {int(dur * 1000)}")
        time.sleep(dur + 0.25)
        self.cmd("mark " + {"开始运行": "start", "答题": "panel-work"}.get(text, "press"))
        self.cmd("down")
        time.sleep(0.09)
        self.cmd("up")


def film(exe: str, ffmpeg: str, out: Path, name: str, theme: str, desktop: bool) -> None:
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        home = Path(tmp)
        prepare(home, theme)
        env = dict(os.environ, HOME=tmp, XDG_CONFIG_HOME=str(home / "config"), XDG_DATA_HOME=str(home / "data"),
                   CHAOXING_DESKTOP_SETTINGS_ORG=ORG, XXTPLUS_TELEMETRY_URL="off", XXTPLUS_HOTFIX="off",
                   XXTPLUS_UPDATE_CHECK="0", XXTPLUS_NO_KEYRING="1", XXTPLUS_PROMO_CONTROL="1",
                   XXTPLUS_PROMO_FFMPEG=ffmpeg, XXTPLUS_TEST_ORIGIN="http://127.0.0.1:9", SLINT_SCALE_FACTOR="1.5")
        w = Window(exe, env)
        try:
            time.sleep(2)
            w.cmd("glide 1180 760 10")
            w.cmd(f"rec {out / (name + '.mp4')}")
            time.sleep(0.8)
            w.press("开始运行")
            time.sleep(1.0)
            w.press("答题", top=200)
            time.sleep(16)
            if desktop:
                subprocess.run(["screencapture", "-x", str(out / "desktop.png")], check=False)
            time.sleep(4)
            print(name, w.cmd("stop"), flush=True)
        finally:
            try:
                w.cmd("quit", check=False)
                w.proc.wait(10)
            except (RuntimeError, OSError, subprocess.TimeoutExpired):
                w.proc.kill()


def main() -> None:
    exe, ffmpeg, out, name = sys.argv[1], sys.argv[2], Path(sys.argv[3]).resolve(), sys.argv[4]
    out.mkdir(parents=True, exist_ok=True)
    film(exe, ffmpeg, out, name, "light", desktop=name == "macos")
    film(exe, ffmpeg, out, name + "-dark", "dark", desktop=False)


if __name__ == "__main__":
    main()
