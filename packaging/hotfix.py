"""Build, sign and revoke hot fixes (rust/crates/xxt-core/src/hotpatch.rs). Developer only.

    .venv\\Scripts\\python packaging\\hotfix.py build --app 1.0.2 --artifacts <folder> --note "…" [--rules pack.json]
    .venv\\Scripts\\python packaging\\hotfix.py build --app 1.0.2 --rules pack.json --note "…"     # values only
    .venv\\Scripts\\python packaging\\hotfix.py revoke 1.0.2 <n>
    .venv\\Scripts\\python packaging\\hotfix.py publish                                          # prints the gh commands

<folder> is the artifact "hotfix-<version>" of the Hotfix build workflow (.github/workflows/hotfix.yml):
one folder per platform (windows-x86_64, linux-x86_64, android-arm64-v8a, android-x86_64) with the
task program and version.txt. Only platforms that are there get the hot fix.

A hot fix is for small fixes of the task core only, built from a branch made from the version's tag.
`build` refuses when the branch changed what a hot fix cannot replace (MAJOR below: the window, the
phone app, the JNI and protocol interfaces, installers, the version): those need a new release.

Signed with the rules pack key (rules.py: %USERPROFILE%\\.xxtplus\\hotfix.key, never in the repository).
Output: .build/hotfix/ (patch-manifest.json and the programs). Uploading is a separate, deliberate step.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import rules  # noqa: E402

ROOT = rules.ROOT
OUT = ROOT / ".build" / "hotfix"
MANIFEST = "patch-manifest.json"  # hotpatch.rs MANIFEST
MAX_FILE = 32 << 20               # hotpatch.rs MAX_FILE
PROGRAMS = {                      # hotpatch.rs program_name
    "windows-x86_64": "chaoxing-worker.exe",
    "linux-x86_64": "chaoxing-worker",
    "android-arm64-v8a": "libxxtplus.so",
    "android-x86_64": "libxxtplus.so",
}
# changes a hot fix cannot carry: what is not in the task program, or what the installed app talks to
MAJOR = (
    "rust/crates/xxt-desktop/",
    "rust/crates/xxt-setup/",
    "rust/crates/xxt-winsetup/",
    "rust/crates/xxt-uninstall/",
    "rust/crates/xxt-preview/",
    "rust/crates/xxt-android/src/jni_exports.rs",
    "rust/crates/xxt-core/src/protocol.rs",
    "rust/crates/xxt-core/src/hotpatch.rs",
    "rust/Cargo.toml",
    "android/",
    "config_template.ini",
    "packaging/linux/",
)


def number(n: int) -> str:
    """hotpatch.rs number: 1 -> 0.0.1, 10 -> 0.1.0."""
    return f"{n // 100}.{n // 10 % 10}.{n % 10}"


def label(app: str, n: int) -> str:
    return f"Version {app}-Hotfix {number(n)}" if n > 0 else f"Version {app}"


def major_changes(changed: list[str]) -> list[str]:
    return [p for p in changed if p.replace("\\", "/").startswith(MAJOR)]


def changed_since(tag: str) -> list[str]:
    out = subprocess.run(["git", "diff", "--name-only", f"{tag}...HEAD"], cwd=ROOT,  # noqa: S603,S607
                         capture_output=True, text=True, check=False)
    if out.returncode != 0:
        sys.exit(f"git diff {tag}...HEAD 失败：{out.stderr.strip()}（热更新要从这个版本的 tag 开出的分支构建）")
    return [line for line in out.stdout.splitlines() if line.strip()]


def current_manifest() -> dict:
    """The channel's manifest, else the last one built here, else a new one."""
    try:
        manifest = rules.read_manifest(rules.fetch(rules.CHANNEL + MANIFEST, limit=512 * 1024))
        if manifest is None:
            sys.exit("渠道上的热更新清单验签失败，拒绝在它上面继续")
        return manifest
    except SystemExit:
        raise
    except Exception as exc:  # noqa: BLE001 - not created yet (404) or offline
        if "404" not in str(exc):
            local = OUT / MANIFEST
            if not local.is_file():
                sys.exit(f"读不到渠道上的热更新清单（{exc}）：联网后再试，否则编号可能比应用记住的小")
        print(f"读不到渠道上的热更新清单（{exc}）")
    local = OUT / MANIFEST
    if local.is_file():
        manifest = rules.read_manifest(local.read_bytes())
        if manifest is None:
            sys.exit("本机上次的热更新清单验签失败，拒绝在它上面继续")
        print("改用本机上次的清单")
        return manifest
    return {"format": rules.FORMAT, "seq": 0, "hotfixes": [], "revoked": []}


def next_number(manifest: dict, app: str) -> int:
    used = [h["n"] for h in manifest["hotfixes"] if h["app"] == app]
    used += [r[1] for r in manifest["revoked"] if r[0] == app]
    return max(used + [0]) + 1


def collect(artifacts: Path, app: str, n: int) -> dict:
    """Copy each platform's program to OUT under its channel name; the manifest's `files`."""
    files = {}
    for platform, program in PROGRAMS.items():
        src = artifacts / platform / program
        if not src.is_file():
            continue
        version = (artifacts / platform / "version.txt")
        built = version.read_text(encoding="utf-8").strip() if version.is_file() else ""
        if built != app:
            sys.exit(f"{platform} 的程序是 {built or '未知版本'} 构建的，不是 {app}")
        data = src.read_bytes()
        if not data or len(data) > MAX_FILE:
            sys.exit(f"{platform} 的程序大小不对（{len(data)} 字节）")
        name = f"lumi-hotfix-{app}-{n}-{platform}" + Path(program).suffix
        OUT.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, OUT / name)
        files[platform] = {"file": name, "size": len(data), "sha256": hashlib.sha256(data).hexdigest()}
    return files


def write(manifest: dict, secret: bytes) -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / MANIFEST
    path.write_text(json.dumps(rules.sign_manifest(secret, manifest), ensure_ascii=False, indent=1), encoding="utf-8")
    if rules.read_manifest(path.read_bytes()) != manifest:
        sys.exit("写出的热更新清单验签不通过")


def cmd_build(args) -> None:
    secret = rules.load_secret()
    app = args.app
    note = args.note.strip()
    if not note:
        sys.exit("--note 要写更新内容（公告里显示）；不重要的更新写“解决了一些已知问题。”")
    values = {}
    if args.rules:
        values = json.loads(Path(args.rules).read_text(encoding="utf-8")).get("values") or {}
        ignored = rules.check_values(values)
        if ignored:
            sys.exit("这些键应用不会用（内置规则里没有，或类型不同）：" + "、".join(ignored))
    if args.artifacts:
        major = major_changes(changed_since(f"v{app}"))
        if major:
            sys.exit("这些改动不能热更新，要发新版：\n  " + "\n  ".join(major))
    manifest = current_manifest()
    n = next_number(manifest, app)
    files = collect(Path(args.artifacts), app, n) if args.artifacts else {}
    if args.artifacts and not files:
        sys.exit(f"{args.artifacts} 里没有任何平台的程序")
    if not files and not values:
        sys.exit("没有程序也没有规则值：没有可发的内容")
    entry = {"app": app, "n": n, "note": note}
    if files:
        entry["files"] = files
    if values:
        entry["rules"] = values
    manifest["hotfixes"].append(entry)
    manifest["seq"] += 1
    write(manifest, secret)
    print(f"{label(app, n)}：{'、'.join(files) or '只改规则值'}；输出：{OUT}")


def cmd_revoke(args) -> None:
    secret = rules.load_secret()
    manifest = current_manifest()
    before = len(manifest["hotfixes"])
    manifest["hotfixes"] = [h for h in manifest["hotfixes"] if not (h["app"] == args.app and h["n"] == args.n)]
    if len(manifest["hotfixes"]) == before:
        sys.exit(f"清单里没有 {label(args.app, args.n)}")
    manifest["revoked"] = sorted({tuple(r) for r in manifest["revoked"]} | {(args.app, args.n)})
    manifest["revoked"] = [list(r) for r in manifest["revoked"]]
    manifest["seq"] += 1
    write(manifest, secret)
    print(f"已撤回 {label(args.app, args.n)}（seq {manifest['seq']}）；上传新的 {MANIFEST} 后生效")


def cmd_publish(_args) -> None:
    manifest = rules.read_manifest((OUT / MANIFEST).read_bytes())
    if manifest is None:
        sys.exit("没有签好的热更新清单：先 build 或 revoke")
    names = [f["file"] for h in manifest["hotfixes"] for f in h.get("files", {}).values()]
    files = [str(OUT / name) for name in names if (OUT / name).is_file()] + [str(OUT / MANIFEST)]
    print("# 先传程序、最后传清单（应用读到清单时程序已经在了）；覆盖同名文件：")
    print(f"gh release upload {rules.TAG} -R {rules.REPO} --clobber " + " ".join(f'"{f}"' for f in files))


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(description="任务核心热更新")
    sub = parser.add_subparsers(dest="cmd", required=True)
    b = sub.add_parser("build")
    b.add_argument("--app", default=rules.app_version(), help="应用版本（热更新只给这个版本）")
    b.add_argument("--artifacts", default="", help="Hotfix build 工作流的产物文件夹")
    b.add_argument("--rules", default="", help="只改规则值时：{\"values\": {...}}")
    b.add_argument("--note", default="", help="更新内容（公告里显示）")
    b.set_defaults(fn=cmd_build)
    r = sub.add_parser("revoke")
    r.add_argument("app")
    r.add_argument("n", type=int)
    r.set_defaults(fn=cmd_revoke)
    sub.add_parser("publish").set_defaults(fn=cmd_publish)
    args = parser.parse_args(argv)
    args.fn(args)


if __name__ == "__main__":
    main()
