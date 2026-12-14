"""packaging/hotfix.py: numbering, what it signs, and refusing changes a hot fix cannot carry.

    .venv\\Scripts\\python -m unittest discover -s packaging
"""

from __future__ import annotations

import contextlib
import hashlib
import io
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import ed25519  # noqa: E402
import hotfix  # noqa: E402
import rules  # noqa: E402

SECRET = bytes(range(32))
PUBLIC = ed25519.public_key(SECRET)


def empty() -> dict:
    return {"format": 1, "seq": 4, "hotfixes": [], "revoked": []}


class HotfixTest(unittest.TestCase):
    def test_labels(self):
        self.assertEqual(hotfix.number(1), "0.0.1")
        self.assertEqual(hotfix.number(10), "0.1.0")
        self.assertEqual(hotfix.number(123), "1.2.3")
        self.assertEqual(hotfix.label("1.0.2", 0), "Version 1.0.2")
        self.assertEqual(hotfix.label("1.0.2", 1), "Version 1.0.2-Hotfix 0.0.1")

    def test_major_changes_are_refused(self):
        changed = ["rust/crates/xxt-core/src/decode.rs", "rust/crates/xxt-desktop/ui/app.slint",
                   "android/app/src/main/java/io/github/kerxs/xxtplus/TaskBridge.kt",
                   "rust/crates/xxt-android/src/bridge.rs", "rust/crates/xxt-android/src/jni_exports.rs"]
        self.assertEqual(hotfix.major_changes(changed), changed[1:2] + changed[2:3] + changed[4:])
        self.assertEqual(hotfix.major_changes(["rust/crates/xxt-core/src/scheduler.rs", "CHANGELOG.md"]), [])

    def test_numbers_count_per_version_and_skip_revoked(self):
        m = {"format": 1, "seq": 9, "hotfixes": [{"app": "1.0.2", "n": 1}, {"app": "1.0.3", "n": 1}],
             "revoked": [["1.0.2", 2]]}
        self.assertEqual(hotfix.next_number(m, "1.0.2"), 3)
        self.assertEqual(hotfix.next_number(m, "1.0.3"), 2)
        self.assertEqual(hotfix.next_number(m, "1.0.4"), 1)

    def run_build(self, out: Path, manifest: dict, *argv: str, changed=()) -> dict:
        with mock.patch.object(rules, "PUBLIC_KEY", PUBLIC), mock.patch.object(hotfix, "OUT", out), \
                mock.patch.object(rules, "load_secret", lambda: SECRET), \
                mock.patch.object(hotfix, "current_manifest", lambda: json.loads(json.dumps(manifest))), \
                mock.patch.object(hotfix, "changed_since", lambda tag: list(changed)), \
                contextlib.redirect_stdout(io.StringIO()):
            hotfix.main(list(argv))
            return rules.read_manifest((out / hotfix.MANIFEST).read_bytes())

    def test_build_signs_programs_of_the_platforms_there(self):
        with tempfile.TemporaryDirectory() as tmp:
            art, out = Path(tmp) / "art", Path(tmp) / "out"
            for platform, body in (("linux-x86_64", b"linux"), ("android-arm64-v8a", b"arm")):
                (art / platform).mkdir(parents=True)
                (art / platform / hotfix.PROGRAMS[platform]).write_bytes(body)
                (art / platform / "version.txt").write_text("1.0.2\n", encoding="utf-8")
            m = self.run_build(out, empty(), "build", "--app", "1.0.2", "--artifacts", str(art), "--note", "修复作业")
            self.assertEqual(m["seq"], 5)
            h = m["hotfixes"][0]
            self.assertEqual((h["app"], h["n"], h["note"]), ("1.0.2", 1, "修复作业"))
            self.assertEqual(sorted(h["files"]), ["android-arm64-v8a", "linux-x86_64"])
            f = h["files"]["android-arm64-v8a"]
            self.assertEqual(f["file"], "lumi-hotfix-1.0.2-1-android-arm64-v8a.so")
            self.assertEqual(f["sha256"], hashlib.sha256(b"arm").hexdigest())
            self.assertEqual((out / f["file"]).read_bytes(), b"arm")
            self.assertEqual(h["files"]["linux-x86_64"]["file"], "lumi-hotfix-1.0.2-1-linux-x86_64")

            # revoked: gone from the list, its number never used again
            with mock.patch.object(rules, "PUBLIC_KEY", PUBLIC), mock.patch.object(hotfix, "OUT", out), \
                    mock.patch.object(rules, "load_secret", lambda: SECRET), \
                    mock.patch.object(hotfix, "current_manifest", lambda: m), \
                    contextlib.redirect_stdout(io.StringIO()):
                hotfix.main(["revoke", "1.0.2", "1"])
                m2 = rules.read_manifest((out / hotfix.MANIFEST).read_bytes())
            self.assertEqual((m2["hotfixes"], m2["revoked"], m2["seq"]), ([], [["1.0.2", 1]], 6))
            self.assertEqual(hotfix.next_number(m2, "1.0.2"), 2)

    def test_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            art, out = Path(tmp) / "art", Path(tmp) / "out"
            (art / "linux-x86_64").mkdir(parents=True)
            (art / "linux-x86_64" / "chaoxing-worker").write_bytes(b"x")
            (art / "linux-x86_64" / "version.txt").write_text("1.0.1", encoding="utf-8")
            base = ("build", "--app", "1.0.2", "--artifacts", str(art), "--note", "n")
            # the window changed: a new release, not a hot fix
            with self.assertRaises(SystemExit) as e:
                self.run_build(out, empty(), *base, changed=["rust/crates/xxt-desktop/src/app.rs"])
            self.assertIn("要发新版", str(e.exception))
            # built from another version
            with self.assertRaises(SystemExit) as e:
                self.run_build(out, empty(), *base)
            self.assertIn("不是 1.0.2", str(e.exception))
            # no note: the notice would be empty
            with self.assertRaises(SystemExit):
                self.run_build(out, empty(), "build", "--app", "1.0.2", "--artifacts", str(art))

    def test_values_only(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "out"
            pack = Path(tmp) / "pack.json"
            pack.write_text(json.dumps({"values": {"chapter.max_tries": 7}}), encoding="utf-8")
            m = self.run_build(out, empty(), "build", "--app", "1.0.2", "--rules", str(pack), "--note", "解决了一些已知问题。")
            h = m["hotfixes"][0]
            self.assertEqual((h["n"], h["rules"], "files" in h), (1, {"chapter.max_tries": 7}, False))
            pack.write_text(json.dumps({"values": {"no.such": 1}}), encoding="utf-8")
            with self.assertRaises(SystemExit):
                self.run_build(out, empty(), "build", "--app", "1.0.2", "--rules", str(pack), "--note", "x")


if __name__ == "__main__":
    unittest.main()
