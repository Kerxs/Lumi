//! xxt-release: what it signs, numbering (seq never goes back, n per version, revoked numbers never
//! reused), the old channel carried over, and refusing what the apps would not accept.

use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::Path;
use xxt_release::*;

const SECRET: [u8; 32] = {
    let mut s = [0u8; 32];
    let mut i = 0;
    while i < 32 {
        s[i] = i as u8;
        i += 1;
    }
    s
};

fn key() -> Key {
    Key::new(SECRET, Key::public_of(SECRET)).unwrap()
}

fn root() -> std::path::PathBuf {
    repo_root()
}

/// A channel: url → (status, body). Records what was asked for.
struct FakeNet {
    files: Vec<(String, Result<Vec<u8>, u16>)>,
    seen: RefCell<Vec<String>>,
}

impl FakeNet {
    fn new() -> Self {
        FakeNet {
            files: vec![],
            seen: RefCell::new(vec![]),
        }
    }
    fn serve(mut self, url: String, body: Result<Vec<u8>, u16>) -> Self {
        self.files.push((url, body));
        self
    }
    fn signed(self, url: String, manifest: &Value) -> Self {
        let body = pretty(&key().sign_manifest(manifest)).into_bytes();
        self.serve(url, Ok(body))
    }
}

impl Fetch for FakeNet {
    fn get(&self, url: &str, _limit: usize) -> Result<Vec<u8>, FetchError> {
        self.seen.borrow_mut().push(url.to_string());
        match self.files.iter().find(|(u, _)| u == url).map(|(_, b)| b.clone()) {
            Some(Ok(b)) => Ok(b),
            Some(Err(status)) => Err(FetchError {
                status: Some(status),
                message: format!("HTTP {status}"),
            }),
            None => Err(FetchError {
                status: Some(404),
                message: "HTTP 404".into(),
            }),
        }
    }
}

fn hotfix_url() -> String {
    format!("{}patch-manifest.json", channel())
}

fn rules_url() -> String {
    format!("{}rules-manifest.json", channel())
}

fn read(out: &Path, name: &str) -> Value {
    key()
        .read_manifest(&std::fs::read(out.join(name)).unwrap())
        .expect("signed with the key")
}

fn empty_hotfixes(seq: i64) -> Value {
    json!({"format": 1, "seq": seq, "hotfixes": [], "revoked": []})
}

// ------------------------------------------------------------------ signatures

#[test]
fn rfc8032_vectors() {
    // RFC 8032, section 7.1, tests 1 and 2: the same signatures as the earlier tool
    for (secret, public, message, signature) in [
        (
            "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
            "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
            "",
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        ),
        (
            "4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb",
            "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
            "72",
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
        ),
    ] {
        let s: [u8; 32] = hex::decode(secret).unwrap().try_into().unwrap();
        let p: [u8; 32] = hex::decode(public).unwrap().try_into().unwrap();
        assert_eq!(Key::public_of(s), p);
        use ed25519_dalek::Signer;
        let sig = ed25519_dalek::SigningKey::from_bytes(&s).sign(&hex::decode(message).unwrap());
        assert_eq!(hex::encode(sig.to_bytes()), signature);
    }
}

#[test]
fn a_key_that_is_not_the_apps_is_refused() {
    assert!(Key::new(SECRET, [7u8; 32]).is_err());
    assert!(Key::new(SECRET, app_public_key()).is_err(), "the test key is not the release key");
}

#[test]
fn what_is_signed_is_sorted_compact_and_keeps_chinese() {
    let m = json!({"seq": 3, "format": 1, "hotfixes": [{"note": "修复/作业", "app": "1.0.2", "n": 1}], "revoked": []});
    assert_eq!(
        canonical(&m),
        r#"{"format":1,"hotfixes":[{"app":"1.0.2","n":1,"note":"修复/作业"}],"revoked":[],"seq":3}"#
    );
    let signed = key().sign_manifest(&m);
    let raw = pretty(&signed).into_bytes();
    // the apps' own check
    let back = xxt_core::rules::read_manifest(&raw, Some(&Key::public_of(SECRET))).unwrap();
    assert_eq!(back["seq"], 3);
    assert!(xxt_core::rules::read_manifest(&raw, None).is_none(), "not the app's key");
    // deterministic: the same manifest, the same file
    assert_eq!(pretty(&key().sign_manifest(&m)).into_bytes(), raw);
}

// ------------------------------------------------------------------ rules packs

#[test]
fn rules_build_and_revoke() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("out");
    let pack = tmp.path().join("pack.json");
    std::fs::write(&pack, r#"{"values": {"manual.relogin_every": 7}}"#).unwrap();
    let k = key();
    let net = FakeNet::new().signed(rules_url(), &json!({"format": 1, "seq": 0, "packages": [], "revoked": []}));
    let cx = Ctx::new(root(), out.clone(), &k, &net);
    let version = app_version(&root()).unwrap();
    assert_eq!(rules_pack::build(&cx, &pack, &version, "", "test").unwrap(), 1);
    let m = read(&out, "rules-manifest.json");
    let pkg = &m["packages"][0];
    assert_eq!((m["seq"].as_i64(), pkg["id"].as_i64()), (Some(1), Some(1)));
    assert_eq!(
        (pkg["app_min"].as_str(), pkg["app_max"].as_str()),
        (Some(version.as_str()), Some(version.as_str()))
    );
    let data = std::fs::read(out.join(pkg["file"].as_str().unwrap())).unwrap();
    assert_eq!(pkg["sha256"].as_str().unwrap(), xxt_core::rules::sha256_hex(&data));
    assert_eq!(
        String::from_utf8(data).unwrap(),
        "{\n \"values\": {\n  \"manual.relogin_every\": 7\n }\n}"
    );

    let net = FakeNet::new().signed(rules_url(), &m);
    let cx = Ctx::new(root(), out.clone(), &k, &net);
    rules_pack::revoke(&cx, 1).unwrap();
    let r = read(&out, "rules-manifest.json");
    assert_eq!(
        (r["seq"].clone(), r["packages"].clone(), r["revoked"].clone()),
        (json!(2), json!([]), json!([1]))
    );
    assert!(rules_pack::revoke(&cx, 9).is_err());
    let cmds = rules_pack::publish(&out, &k).unwrap();
    assert!(cmds
        .last()
        .unwrap()
        .starts_with("gh release upload hotfix-channel -R Kerxs/Lumi --clobber"));
}

#[test]
fn unknown_or_wrongly_typed_keys_are_refused() {
    let values = json!({"manual.relogin_every": "7", "no.such.key": 1});
    assert_eq!(
        check_values(&root(), values.as_object().unwrap()).unwrap(),
        vec!["manual.relogin_every".to_string(), "no.such.key".to_string()]
    );
}

#[test]
fn a_new_channel_continues_the_old_seq() {
    // the apps remember the last seq: a new channel's first manifest must not be lower
    assert_eq!(xxt_core::rules::REPO, "Kerxs/Lumi");
    let old = json!({"format": 1, "seq": 7, "revoked": [2], "packages": [{"id": 3}, {"id": 5}]});
    let fresh = rules_pack::carried_over(&old);
    assert_eq!(fresh, json!({"format": 1, "seq": 7, "packages": [], "revoked": [2, 3, 5]}));
    let tmp = tempfile::tempdir().unwrap();
    let k = key();
    let legacy = format!("{}rules-manifest.json", legacy_channel());
    let net = FakeNet::new().signed(legacy.clone(), &old);
    let cx = Ctx::new(root(), tmp.path().to_path_buf(), &k, &net);
    assert_eq!(rules_pack::current(&cx).unwrap(), fresh);
    assert_eq!(*net.seen.borrow(), vec![rules_url(), legacy.clone()]);

    // the old channel unreadable (not a 404): refuse rather than start below the apps' seq
    let net = FakeNet::new().serve(legacy, Err(503));
    let cx = Ctx::new(root(), tmp.path().to_path_buf(), &k, &net);
    assert!(rules_pack::current(&cx).is_err());
}

#[test]
fn a_badly_signed_channel_is_not_built_on() {
    let tmp = tempfile::tempdir().unwrap();
    let k = key();
    let net = FakeNet::new().serve(hotfix_url(), Ok(b"{\"payload\":\"{}\",\"signature\":\"00\"}".to_vec()));
    let cx = Ctx::new(root(), tmp.path().to_path_buf(), &k, &net);
    assert!(hotfix::current(&cx).unwrap_err().contains("验签失败"));
}

// ------------------------------------------------------------------ hot fixes

#[test]
fn labels() {
    assert_eq!(xxt_core::hotpatch::number(1), "0.0.1");
    assert_eq!(xxt_core::hotpatch::number(10), "0.1.0");
    assert_eq!(xxt_core::hotpatch::number(123), "1.2.3");
    assert_eq!(xxt_core::hotpatch::label("1.0.2", 0), "Version 1.0.2");
    assert_eq!(xxt_core::hotpatch::label("1.0.2", 1), "Version 1.0.2-Hotfix 0.0.1");
}

#[test]
fn major_changes_are_refused() {
    let changed: Vec<String> = [
        "rust/crates/xxt-core/src/decode.rs",
        "rust/crates/xxt-desktop/ui/app.slint",
        "android/app/src/main/java/io/github/kerxs/xxtplus/TaskBridge.kt",
        "rust/crates/xxt-android/src/bridge.rs",
        "rust/crates/xxt-android/src/jni_exports.rs",
    ]
    .map(String::from)
    .to_vec();
    assert_eq!(
        hotfix::major_changes(&changed),
        vec![changed[1].clone(), changed[2].clone(), changed[4].clone()]
    );
    assert!(hotfix::major_changes(&["rust/crates/xxt-core/src/scheduler.rs".into(), "CHANGELOG.md".into()]).is_empty());
}

#[test]
fn numbers_count_per_version_and_skip_revoked() {
    let m = json!({"format": 1, "seq": 9, "hotfixes": [{"app": "1.0.2", "n": 1}, {"app": "1.0.3", "n": 1}],
                   "revoked": [["1.0.2", 2]]});
    assert_eq!(hotfix::next_number(&m, "1.0.2"), 3);
    assert_eq!(hotfix::next_number(&m, "1.0.3"), 2);
    assert_eq!(hotfix::next_number(&m, "1.0.4"), 1);
}

fn artifacts(dir: &Path, programs: &[(&str, &[u8], &str)]) {
    for (platform, body, version) in programs {
        let d = dir.join(platform);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(xxt_core::hotpatch::program_name(platform)), body).unwrap();
        std::fs::write(d.join("version.txt"), format!("{version}\n")).unwrap();
    }
}

fn no_changes(_base: &str) -> Res<Vec<String>> {
    Ok(vec![])
}

#[test]
fn hotfix_build_signs_the_programs_there_then_revoke() {
    let tmp = tempfile::tempdir().unwrap();
    let (art, out) = (tmp.path().join("art"), tmp.path().join("out"));
    artifacts(&art, &[("linux-x86_64", b"linux", "1.0.2"), ("android-arm64-v8a", b"arm", "1.0.2")]);
    let k = key();
    let net = FakeNet::new().signed(hotfix_url(), &empty_hotfixes(4));
    let cx = Ctx::new(root(), out.clone(), &k, &net);
    let b = hotfix::Build {
        app: "1.0.2",
        artifacts: Some(&art),
        rules: None,
        note: "修复作业",
        base: None,
    };
    assert_eq!(hotfix::build(&cx, &b, &no_changes).unwrap(), 1);
    let m = read(&out, "patch-manifest.json");
    assert_eq!(m["seq"], 5);
    let h = &m["hotfixes"][0];
    assert_eq!(
        (h["app"].as_str(), h["n"].as_i64(), h["note"].as_str()),
        (Some("1.0.2"), Some(1), Some("修复作业"))
    );
    let mut platforms: Vec<&String> = h["files"].as_object().unwrap().keys().collect();
    platforms.sort();
    assert_eq!(platforms, ["android-arm64-v8a", "linux-x86_64"]);
    let f = &h["files"]["android-arm64-v8a"];
    assert_eq!(f["file"], "lumi-hotfix-1.0.2-1-android-arm64-v8a.so");
    assert_eq!(f["sha256"].as_str().unwrap(), xxt_core::rules::sha256_hex(b"arm"));
    assert_eq!(std::fs::read(out.join(f["file"].as_str().unwrap())).unwrap(), b"arm");
    assert_eq!(h["files"]["linux-x86_64"]["file"], "lumi-hotfix-1.0.2-1-linux-x86_64");
    assert!(cx.log.borrow().iter().any(|l| l.starts_with("Version 1.0.2-Hotfix 0.0.1：")));
    // the app picks it
    let picked = xxt_core::hotpatch::select(m.as_object().unwrap(), "1.0.2", "android-arm64-v8a", &[]);
    assert_eq!(picked.map(|h| h.n), Some(1));

    // publish: programs first, the manifest last
    let cmd = hotfix::publish(&out, &k).unwrap().pop().unwrap();
    assert!(cmd.ends_with("patch-manifest.json\""), "{cmd}");
    assert!(cmd.contains("lumi-hotfix-1.0.2-1-linux-x86_64\""), "{cmd}");

    // revoked: gone from the list, its number never used again
    let net = FakeNet::new().signed(hotfix_url(), &m);
    let cx = Ctx::new(root(), out.clone(), &k, &net);
    hotfix::revoke(&cx, "1.0.2", 1).unwrap();
    let m2 = read(&out, "patch-manifest.json");
    assert_eq!(
        (m2["hotfixes"].clone(), m2["revoked"].clone(), m2["seq"].clone()),
        (json!([]), json!([["1.0.2", 1]]), json!(6))
    );
    assert_eq!(hotfix::next_number(&m2, "1.0.2"), 2);
    assert!(hotfix::revoke(&cx, "1.0.2", 5).is_err());
}

#[test]
fn hotfix_build_refuses() {
    let tmp = tempfile::tempdir().unwrap();
    let (art, out) = (tmp.path().join("art"), tmp.path().join("out"));
    artifacts(&art, &[("linux-x86_64", b"x", "1.0.1")]);
    let k = key();
    let net = FakeNet::new().signed(hotfix_url(), &empty_hotfixes(4));
    let cx = Ctx::new(root(), out.clone(), &k, &net);
    let b = hotfix::Build {
        app: "1.0.2",
        artifacts: Some(&art),
        rules: None,
        note: "n",
        base: None,
    };
    // the window changed: a new release, not a hot fix (compared with the version's tag)
    let bases = RefCell::new(vec![]);
    let desktop = |base: &str| {
        bases.borrow_mut().push(base.to_string());
        Ok(vec!["rust/crates/xxt-desktop/src/app.rs".to_string()])
    };
    assert!(hotfix::build(&cx, &b, &desktop).unwrap_err().contains("要发新版"));
    assert_eq!(*bases.borrow(), ["v1.0.2"]);
    let b2 = hotfix::Build {
        base: Some("e51719a"),
        ..b
    };
    let _ = hotfix::build(&cx, &b2, &desktop);
    assert_eq!(bases.borrow()[1], "e51719a");
    // built from another version
    assert!(hotfix::build(&cx, &b, &no_changes).unwrap_err().contains("不是 1.0.2"));
    // no note: the notice would be empty
    let b3 = hotfix::Build { note: " ", ..b };
    assert!(hotfix::build(&cx, &b3, &no_changes).is_err());
    // nothing was written
    assert!(!out.join("patch-manifest.json").exists());
    // the channel unreachable and nothing built here before: refuse rather than reuse a seq
    let net = FakeNet::new().serve(hotfix_url(), Err(503));
    artifacts(&art, &[("linux-x86_64", b"x", "1.0.2")]);
    let cx = Ctx::new(root(), out.clone(), &k, &net);
    assert!(hotfix::build(&cx, &b, &no_changes).unwrap_err().contains("联网后再试"));
}

#[test]
fn hotfix_with_values_only() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("out");
    let pack = tmp.path().join("pack.json");
    std::fs::write(&pack, r#"{"values": {"chapter.max_tries": 7}}"#).unwrap();
    let k = key();
    let net = FakeNet::new().signed(hotfix_url(), &empty_hotfixes(4));
    let cx = Ctx::new(root(), out.clone(), &k, &net);
    let b = hotfix::Build {
        app: "1.0.2",
        artifacts: None,
        rules: Some(&pack),
        note: "解决了一些已知问题。",
        base: None,
    };
    hotfix::build(&cx, &b, &no_changes).unwrap();
    let h = read(&out, "patch-manifest.json")["hotfixes"][0].clone();
    assert_eq!(
        (h["n"].clone(), h["rules"].clone(), h.get("files").is_some()),
        (json!(1), json!({"chapter.max_tries": 7}), false)
    );
    std::fs::write(&pack, r#"{"values": {"no.such": 1}}"#).unwrap();
    assert!(hotfix::build(&cx, &b, &no_changes).is_err());
}
