//! Build, sign and revoke rules packs and hot fixes. Developer only (see lib.rs).
//!
//!   cargo run -p xxt-release -- rules genkey                     # once: private key + public key
//!   cargo run -p xxt-release -- rules build pack.json [--app 1.2.0] [--app-min …] --note "…"
//!   cargo run -p xxt-release -- rules revoke <id>
//!   cargo run -p xxt-release -- rules publish                    # prints the gh commands
//!   cargo run -p xxt-release -- hotfix build --app <版本> --artifacts <文件夹> --note "…" [--rules pack.json] [--base <提交>]
//!   cargo run -p xxt-release -- hotfix build --app <版本> --rules pack.json --note "…"    # values only
//!   cargo run -p xxt-release -- hotfix revoke <版本> <n>
//!   cargo run -p xxt-release -- hotfix publish                   # prints the gh commands
//!   cargo run -p xxt-release -- release notes --files <文件夹> --text <更新内容.md> [--app <版本>]
//!                                                                # the release page with its download table
//!
//! Output: .build/release/notes.md, .build/rules/ and .build/hotfix/ (`--out <文件夹>` to write elsewhere, e.g. a dry run).
//! Works on the checkout the current folder is in (`work_root`): for a hot fix, build this tool
//! from main and run it inside the hot fix branch, e.g.
//!   cargo run --manifest-path <main>\rust\Cargo.toml -p xxt-release -- hotfix build …
//! Uploading is a separate, deliberate step: publish only prints the commands.

use std::path::{Path, PathBuf};
use xxt_release::*;

const USAGE: &str = "用法：xxt-release rules genkey|build <pack.json> [--app] [--app-min] [--note]|revoke <id>|publish
       xxt-release hotfix build --app <版本> [--artifacts <文件夹>] [--rules <pack.json>] --note \"…\" [--base <提交>]|revoke <版本> <n>|publish
       xxt-release release notes --files <安装文件所在文件夹> --text <更新内容.md> [--app <版本>]
       都可加 --out <文件夹>";

struct Args {
    positional: Vec<String>,
    options: Vec<(String, String)>,
}

impl Args {
    fn parse(raw: &[String], known: &[&str]) -> Result<Args, String> {
        let mut a = Args {
            positional: vec![],
            options: vec![],
        };
        let mut it = raw.iter();
        while let Some(x) = it.next() {
            if let Some(name) = x.strip_prefix("--") {
                let (name, value) = match name.split_once('=') {
                    Some((n, v)) => (n.to_string(), v.to_string()),
                    None => (name.to_string(), it.next().cloned().ok_or(format!("--{name} 缺少值"))?),
                };
                if !known.contains(&name.as_str()) {
                    return Err(format!("不认识的参数 --{name}"));
                }
                a.options.push((name, value));
            } else {
                a.positional.push(x.clone());
            }
        }
        Ok(a)
    }

    fn opt(&self, name: &str) -> Option<&str> {
        self.options.iter().rev().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    fn one(&self, what: &str) -> Result<&str, String> {
        match self.positional.as_slice() {
            [x] => Ok(x),
            _ => Err(format!("要一个参数：{what}")),
        }
    }
}

fn number(text: &str) -> Result<i64, String> {
    text.parse().map_err(|_| format!("{text} 不是数字"))
}

fn run(argv: &[String]) -> Result<(), String> {
    let root = work_root();
    let (group, cmd, rest) = match argv {
        [g, c, rest @ ..] => (g.as_str(), c.as_str(), rest),
        _ => return Err(USAGE.into()),
    };
    let default_out = |name: &str| root.join(".build").join(name);
    match (group, cmd) {
        ("rules", "genkey") => {
            let path = key_path();
            let public = genkey(&path)?;
            println!("私钥已保存到 {}（请另外备份，不要放进仓库）", path.display());
            println!("公钥（写进 rules.rs 的 PUBLIC_KEY）：{public}");
        }
        ("rules", "build") => {
            let a = Args::parse(rest, &["app", "app-min", "note", "out"])?;
            let pack = PathBuf::from(a.one("规则包 JSON")?);
            let app = match a.opt("app") {
                Some(v) => v.to_string(),
                None => app_version(&root)?,
            };
            let out = a.opt("out").map(PathBuf::from).unwrap_or_else(|| default_out("rules"));
            let key = load_key()?;
            let cx = Ctx::new(root.clone(), out, &key, &Net);
            rules_pack::build(&cx, &pack, &app, a.opt("app-min").unwrap_or(""), a.opt("note").unwrap_or(""))?;
        }
        ("rules", "revoke") => {
            let a = Args::parse(rest, &["out"])?;
            let id = number(a.one("规则包编号")?)?;
            let out = a.opt("out").map(PathBuf::from).unwrap_or_else(|| default_out("rules"));
            let key = load_key()?;
            rules_pack::revoke(&Ctx::new(root.clone(), out, &key, &Net), id)?;
        }
        ("rules", "publish") => {
            let a = Args::parse(rest, &["out"])?;
            let out = a.opt("out").map(PathBuf::from).unwrap_or_else(|| default_out("rules"));
            for line in rules_pack::publish(&out, &load_key()?)? {
                println!("{line}");
            }
        }
        ("hotfix", "build") => {
            let a = Args::parse(rest, &["app", "artifacts", "rules", "note", "base", "out"])?;
            if !a.positional.is_empty() {
                return Err(USAGE.into());
            }
            let app = match a.opt("app") {
                Some(v) => v.to_string(),
                None => app_version(&root)?,
            };
            let out = a.opt("out").map(PathBuf::from).unwrap_or_else(|| default_out("hotfix"));
            let key = load_key()?;
            let cx = Ctx::new(root.clone(), out, &key, &Net);
            let b = hotfix::Build {
                app: &app,
                artifacts: a.opt("artifacts").filter(|s| !s.is_empty()).map(Path::new),
                rules: a.opt("rules").filter(|s| !s.is_empty()).map(Path::new),
                note: a.opt("note").unwrap_or(""),
                base: a.opt("base").filter(|s| !s.is_empty()),
            };
            hotfix::build(&cx, &b, &|base| hotfix::changed_since(&root, base))?;
        }
        ("hotfix", "revoke") => {
            let a = Args::parse(rest, &["out"])?;
            let (app, n) = match a.positional.as_slice() {
                [app, n] => (app.clone(), number(n)?),
                _ => return Err("要两个参数：<版本> <n>".into()),
            };
            let out = a.opt("out").map(PathBuf::from).unwrap_or_else(|| default_out("hotfix"));
            let key = load_key()?;
            hotfix::revoke(&Ctx::new(root.clone(), out, &key, &Net), &app, n)?;
        }
        ("hotfix", "publish") => {
            let a = Args::parse(rest, &["out"])?;
            let out = a.opt("out").map(PathBuf::from).unwrap_or_else(|| default_out("hotfix"));
            for line in hotfix::publish(&out, &load_key()?)? {
                println!("{line}");
            }
        }
        ("release", "notes") => {
            let a = Args::parse(rest, &["app", "files", "text", "out"])?;
            let app = match a.opt("app") {
                Some(v) => v.to_string(),
                None => app_version(&root)?,
            };
            let files = PathBuf::from(a.opt("files").ok_or(USAGE)?);
            let news = a.opt("text").ok_or(USAGE)?;
            let news = std::fs::read_to_string(news).map_err(|e| format!("读不了 {news}：{e}"))?;
            let page = notes::page(&app, &news, &files)?;
            let out = a.opt("out").map(PathBuf::from).unwrap_or_else(|| default_out("release"));
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            let path = out.join("notes.md");
            std::fs::write(&path, &page.text).map_err(|e| e.to_string())?;
            println!("发布页：{}", path.display());
            if !page.missing.is_empty() {
                println!("没有找到安装文件，表里没有：{}", page.missing.join("、"));
            }
            println!("用户同意后再发布：");
            println!("{}", notes::publish(&app, &path, &files, &page.files));
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&argv) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
