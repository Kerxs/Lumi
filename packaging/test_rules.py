"""packaging/rules.py: signatures (RFC 8032), what it writes, and numbering on a new channel.

    .venv\\Scripts\\python -m unittest discover -s packaging
"""

from __future__ import annotations

import contextlib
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
import rules  # noqa: E402

SECRET = bytes(range(32))
PUBLIC = ed25519.public_key(SECRET)


class Ed25519Test(unittest.TestCase):
    # RFC 8032, section 7.1, tests 1 and 2
    VECTORS = [
        ("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
         "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a", "",
         "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46b"
         "d25bf5f0595bbe24655141438e7a100b"),
        ("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb",
         "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c", "72",
         "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c"
         "387b2eaeb4302aeeb00d291612bb0c00"),
    ]

    def test_rfc_vectors(self):
        for secret, public, message, signature in self.VECTORS:
            secret, public, message, signature = map(bytes.fromhex, (secret, public, message, signature))
            self.assertEqual(ed25519.public_key(secret), public)
            self.assertEqual(ed25519.sign(secret, message), signature)
            self.assertTrue(ed25519.verify(public, message, signature))

    def test_tampering_fails(self):
        signature = ed25519.sign(SECRET, b"hello")
        self.assertTrue(ed25519.verify(PUBLIC, b"hello", signature))
        self.assertFalse(ed25519.verify(PUBLIC, b"hellp", signature))
        broken = bytearray(signature)
        broken[5] ^= 1
        self.assertFalse(ed25519.verify(PUBLIC, b"hello", bytes(broken)))


class ToolTest(unittest.TestCase):
    def test_build_and_revoke(self):
        empty = {"format": 1, "seq": 0, "packages": [], "revoked": []}
        with tempfile.TemporaryDirectory() as out:
            pack = Path(out) / "pack.json"
            pack.write_text(json.dumps({"values": {"manual.relogin_every": 7}}), encoding="utf-8")
            with mock.patch.object(rules, "PUBLIC_KEY", PUBLIC), mock.patch.object(rules, "OUT", Path(out)), \
                    mock.patch.object(rules, "load_secret", lambda: SECRET), \
                    mock.patch.object(rules, "current_manifest", lambda: json.loads(json.dumps(empty))), \
                    contextlib.redirect_stdout(io.StringIO()):
                rules.main(["build", str(pack), "--note", "test"])
                manifest = rules.read_manifest((Path(out) / rules.MANIFEST).read_bytes())
                self.assertIsNotNone(manifest)
                pkg = manifest["packages"][0]
                version = rules.app_version()
                self.assertEqual((manifest["seq"], pkg["id"], pkg["app_min"], pkg["app_max"]), (1, 1, version, version))
                self.assertEqual(rules.hashlib.sha256((Path(out) / pkg["file"]).read_bytes()).hexdigest(), pkg["sha256"])
                with mock.patch.object(rules, "current_manifest", lambda: manifest):
                    rules.main(["revoke", "1"])
                revoked = rules.read_manifest((Path(out) / rules.MANIFEST).read_bytes())
                self.assertEqual((revoked["seq"], revoked["packages"], revoked["revoked"]), (2, [], [1]))

    def test_unknown_or_wrongly_typed_keys_are_refused(self):
        self.assertEqual(rules.check_values({"manual.relogin_every": "7", "no.such.key": 1}),
                         ["manual.relogin_every", "no.such.key"])

    def test_signed_with_another_key_is_refused(self):
        signed = json.dumps(rules.sign_manifest(SECRET, {"format": 1, "seq": 3})).encode()
        self.assertIsNone(rules.read_manifest(signed))           # not the app's key
        self.assertEqual(rules.read_manifest(signed, PUBLIC)["seq"], 3)

    def test_new_channel_continues_the_old_seq(self):
        """The apps remember the last seq: a new channel's first manifest must not be lower."""
        self.assertEqual(rules.REPO, "Kerxs/Lumi")
        old = {"format": 1, "seq": 7, "revoked": [2], "packages": [{"id": 3}, {"id": 5}]}
        fresh = rules.carried_over(old)
        self.assertEqual((fresh["seq"], fresh["packages"], fresh["revoked"]), (7, [], [2, 3, 5]))
        seen = []

        def fake_fetch(url, *a, **k):
            seen.append(url)
            if url.startswith(rules.CHANNEL):
                raise OSError("HTTP Error 404: Not Found")
            return b"signed"

        with tempfile.TemporaryDirectory() as out, mock.patch.object(rules, "OUT", Path(out)), \
                mock.patch.object(rules, "fetch", fake_fetch), \
                mock.patch.object(rules, "read_manifest", lambda raw, key=None: old), \
                contextlib.redirect_stdout(io.StringIO()):
            got = rules.current_manifest()
        self.assertEqual(seen, [rules.CHANNEL + rules.MANIFEST, rules.LEGACY_CHANNEL + rules.MANIFEST])
        self.assertEqual(got, fresh)


if __name__ == "__main__":
    unittest.main()
