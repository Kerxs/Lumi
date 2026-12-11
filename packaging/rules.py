"""Build, sign and revoke the task rules packs (rust/crates/xxt-core/src/rules.rs). Developer only.

    .venv\\Scripts\\python packaging\\rules.py genkey                 # once: private key + public key
    .venv\\Scripts\\python packaging\\rules.py build pack.json [--app 1.0.0] [--app-min …] --note "…"
    .venv\\Scripts\\python packaging\\rules.py revoke <id>
    .venv\\Scripts\\python packaging\\rules.py publish                # prints the gh commands

pack.json is {"values": {...}}: only keys of the built-in rust/crates/xxt-core/resource/rules.json
with the same JSON type are used. Output: .build/rules/ (rules-manifest.json, xxtplus-rules-<id>.json).
Uploading is a separate, deliberate step (publish prints the commands).

The private key is %USERPROFILE%\\.xxtplus\\hotfix.key (override: XXTPLUS_HOTFIX_KEY), never in the
repository; the public key is rules.rs PUBLIC_KEY. Back it up: without it no pack can be signed until
an app release ships a new public key.

The apps remember the last seq they saw and refuse a lower one. The current manifest is read from the
channel (or .build/rules/), so ids and seq keep going up; when the channel has none yet, numbering
continues from the older channel (LEGACY_CHANNEL), whose seq the apps of old installs carry over.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import ssl
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent))

import ed25519  # noqa: E402

OUT = ROOT / ".build" / "rules"
DEFAULTS = ROOT / "rust" / "crates" / "xxt-core" / "resource" / "rules.json"
MANIFEST = "rules-manifest.json"
MAX_PACK = 256 * 1024
FORMAT = 1
TAG = "hotfix-channel"
REPO = "Kerxs/Lumi"                                    # rules.rs REPO
PUBLIC_KEY = bytes.fromhex("d99f076dac5857da0b606022cd4462e7125412641b8bec6abf726b24b8f2d826")  # rules.rs
CHANNEL = f"https://github.com/{REPO}/releases/download/{TAG}/"
LEGACY_CHANNEL = f"https://github.com/Kerxs/XueXiTong-Plus/releases/download/{TAG}/"


def app_version() -> str:
    text = (ROOT / "rust" / "Cargo.toml").read_text(encoding="utf-8")
    return re.search(r'(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"', text).group(1)


def key_path() -> Path:
    return Path(os.environ.get("XXTPLUS_HOTFIX_KEY") or Path.home() / ".xxtplus" / "hotfix.key")


def load_secret() -> bytes:
    path = key_path()
    if not path.is_file():
        sys.exit(f"没有私钥 {path}：先运行 genkey")
    secret = bytes.fromhex(path.read_text(encoding="ascii").strip())
    if ed25519.public_key(secret) != PUBLIC_KEY:
        sys.exit("私钥和 PUBLIC_KEY 不匹配：应用不会接受这个私钥签的包")
    return secret


def sign_manifest(secret: bytes, manifest: dict) -> dict:
    """The channel file for a manifest (rules.rs read_manifest checks it)."""
    payload = json.dumps(manifest, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    return {"payload": payload, "signature": ed25519.sign(secret, payload.encode("utf-8")).hex()}


def read_manifest(raw: bytes, key: bytes | None = None) -> dict | None:
    """The manifest inside a channel file, or None unless it is signed with ``key``."""
    try:
        outer = json.loads(raw.decode("utf-8"))
        payload, signature = outer["payload"], bytes.fromhex(outer["signature"])
        if not isinstance(payload, str) or not ed25519.verify(key or PUBLIC_KEY, payload.encode("utf-8"), signature):
            return None
        manifest = json.loads(payload)
        if manifest.get("format") != FORMAT or not isinstance(manifest.get("seq"), int):
            return None
        return manifest
    except Exception:  # noqa: BLE001
        return None


def fetch(url: str, timeout: float = 15, limit: int = 256 * 1024) -> bytes:
    # url is one of the two fixed https channel addresses
    request = urllib.request.Request(url, headers={"User-Agent": "lumi-rules"})  # noqa: S310
    with urllib.request.urlopen(request, timeout=timeout, context=ssl.create_default_context()) as response:  # noqa: S310
        data = response.read(limit + 1)
    if len(data) > limit:
        raise ValueError("too large")
    return data


def fetch_manifest(url: str) -> dict:
    manifest = read_manifest(fetch(url))
    if manifest is None:
        sys.exit(f"{url} 验签失败，拒绝在它上面继续")
    return manifest


def carried_over(old: dict) -> dict:
    """A fresh manifest that keeps counting where ``old`` stopped: its seq, and every old id as
    revoked (those packs are not for this app, and new ids never reuse them)."""
    ids = [p["id"] for p in old.get("packages", [])] + list(old.get("revoked", []))
    return {"format": FORMAT, "seq": old["seq"], "packages": [], "revoked": sorted(set(ids))}


def current_manifest() -> dict:
    """The channel's manifest, else the last one built here, else the older channel's carried
    over, else a new one."""
    try:
        return fetch_manifest(CHANNEL + MANIFEST)
    except SystemExit:
        raise
    except Exception as exc:  # noqa: BLE001 - not created yet (404) or offline
        print(f"读不到渠道上的规则清单（{exc}）")
    local = OUT / MANIFEST
    if local.is_file():
        manifest = read_manifest(local.read_bytes())
        if manifest is None:
            sys.exit("本机上次的规则清单验签失败，拒绝在它上面继续")
        print("改用本机上次的清单")
        return manifest
    try:
        old = fetch_manifest(LEGACY_CHANNEL + MANIFEST)
        print(f"渠道还没有清单：接着旧渠道编号（seq {old['seq']}）")
        return carried_over(old)
    except SystemExit:
        raise
    except Exception as exc:  # noqa: BLE001
        if "404" not in str(exc):
            sys.exit(f"读不到旧渠道的规则清单（{exc}）：联网后再试，否则编号可能比应用记住的小")
        print("旧渠道也没有规则清单：从头开始")
    return {"format": FORMAT, "seq": 0, "packages": [], "revoked": []}


def write(manifest: dict, secret: bytes) -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / MANIFEST
    path.write_text(json.dumps(sign_manifest(secret, manifest), ensure_ascii=False, indent=1), encoding="utf-8")
    if read_manifest(path.read_bytes()) != manifest:
        sys.exit("写出的规则清单验签不通过")


def check_values(values: dict) -> list[str]:
    """Keys the app would ignore: not in the built-in set, or a different JSON type."""
    defaults = json.loads(DEFAULTS.read_text(encoding="utf-8"))
    kind = lambda v: "number" if isinstance(v, (int, float)) and not isinstance(v, bool) else type(v).__name__  # noqa: E731
    return [k for k, v in values.items() if k not in defaults or kind(v) != kind(defaults[k])]


def cmd_genkey(_args) -> None:
    path = key_path()
    if path.exists():
        sys.exit(f"{path} 已存在，不覆盖")
    secret = ed25519.new_secret()
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(secret.hex(), encoding="ascii")
    print(f"私钥已保存到 {path}（请另外备份，不要放进仓库）")
    print(f"公钥（写进 rules.rs 和本文件的 PUBLIC_KEY）：{ed25519.public_key(secret).hex()}")


def cmd_build(args) -> None:
    secret = load_secret()
    values = json.loads(Path(args.pack).read_text(encoding="utf-8")).get("values")
    if not isinstance(values, dict) or not values:
        sys.exit("规则包要写成 {\"values\": {...}}")
    ignored = check_values(values)
    if ignored:
        sys.exit("这些键应用不会用（内置规则里没有，或类型不同）：" + "、".join(ignored))
    data = json.dumps({"values": values}, ensure_ascii=False, sort_keys=True, indent=1).encode("utf-8")
    if len(data) > MAX_PACK:
        sys.exit("规则包超过上限")
    manifest = current_manifest()
    new_id = max([p["id"] for p in manifest["packages"]] + list(manifest["revoked"]) + [0]) + 1
    pkg = {"id": new_id, "app_min": args.app_min or args.app, "app_max": args.app,
           "file": f"xxtplus-rules-{new_id}.json", "size": len(data),
           "sha256": hashlib.sha256(data).hexdigest(), "note": args.note or ""}
    manifest["packages"].append(pkg)
    manifest["seq"] += 1
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / pkg["file"]).write_bytes(data)
    write(manifest, secret)
    print(f"规则包 #{new_id}：{len(values)} 项，适用 {pkg['app_min']} – {pkg['app_max']}；输出：{OUT}")


def cmd_revoke(args) -> None:
    secret = load_secret()
    manifest = current_manifest()
    before = len(manifest["packages"])
    manifest["packages"] = [p for p in manifest["packages"] if p["id"] != args.id]
    if len(manifest["packages"]) == before:
        sys.exit(f"规则清单里没有 #{args.id}")
    manifest["revoked"] = sorted(set(manifest["revoked"]) | {args.id})
    manifest["seq"] += 1
    write(manifest, secret)
    print(f"已撤回规则包 #{args.id}（seq {manifest['seq']}）；上传新的 {MANIFEST} 后生效")


def cmd_publish(_args) -> None:
    manifest = read_manifest((OUT / MANIFEST).read_bytes())
    if manifest is None:
        sys.exit("没有签好的规则清单：先 build 或 revoke")
    files = [str(OUT / MANIFEST)] + [str(OUT / p["file"]) for p in manifest["packages"] if (OUT / p["file"]).is_file()]
    print(f'# 第一次先建渠道：gh release create {TAG} -R {REPO} --prerelease --title "任务规则渠道" --notes "应用自动下载的任务规则"')
    print("# 上传（覆盖同名文件）：")
    print(f"gh release upload {TAG} -R {REPO} --clobber " + " ".join(f'"{f}"' for f in files))


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(description="任务规则包")
    sub = parser.add_subparsers(dest="cmd", required=True)
    sub.add_parser("genkey").set_defaults(fn=cmd_genkey)
    b = sub.add_parser("build")
    b.add_argument("pack", help="规则包 JSON：{\"values\": {...}}")
    b.add_argument("--app", default=app_version(), help="适用的应用版本（最高）")
    b.add_argument("--app-min", default="", help="适用的最低应用版本，默认同 --app")
    b.add_argument("--note", default="", help="这个包改了什么（只给自己看）")
    b.set_defaults(fn=cmd_build)
    r = sub.add_parser("revoke")
    r.add_argument("id", type=int)
    r.set_defaults(fn=cmd_revoke)
    sub.add_parser("publish").set_defaults(fn=cmd_publish)
    args = parser.parse_args(argv)
    args.fn(args)


if __name__ == "__main__":
    main()
