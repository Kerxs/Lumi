//! The text of a release page: what is new, then the downloads by system as badges, each a direct
//! link to its file. Only files that are there get a badge. The addresses stand at the very end, as
//! Markdown references: up to 1.2.1 the apps show this text as it is when they offer an update.

use crate::Res;
use std::path::Path;
use xxt_core::rules::REPO;

/// One download. `{v}` in `file` is the version.
struct Download {
    system: &'static str,
    file: &'static str,
    kind: &'static str,
    /// The processors one file is for.
    runs_on: &'static str,
    color: &'static str,
    logo: &'static str,
    /// What has to be known to install it, for the lines under the table.
    help: &'static str,
}

const DOWNLOADS: [Download; 6] = [
    Download {
        system: "Android",
        file: "Lumi-Android-{v}.apk",
        kind: "APK",
        runs_on: "ARM64 · x64",
        color: "1f883d",
        logo: "?logo=android&logoColor=3DDC84",
        help: "7.0 及以上，安装时允许“安装未知应用”。",
    },
    Download {
        system: "Windows",
        file: "Lumi-Setup-{v}.exe",
        kind: "Setup",
        runs_on: "x64",
        color: "2d7d9a",
        logo: "",
        help: "10 / 11，按当前用户安装，不需要管理员权限。",
    },
    Download {
        system: "macOS",
        file: "Lumi-macOS-universal-{v}.dmg",
        kind: "DMG",
        runs_on: "Apple Silicon · Intel",
        color: "0d1117",
        logo: "?logo=apple&logoColor=white",
        help: "测试版，还没有在真机上验证过。11 及以上，拖进“应用程序”；第一次打开被拦下时，到“系统设置 → 隐私与安全性”里点“仍要打开”。",
    },
    Download {
        system: "Linux",
        file: "Lumi-Linux-x86_64-{v}.tar.xz",
        kind: "tar.xz",
        runs_on: "x64",
        color: "dd4b25",
        logo: "?logo=linux&logoColor=white",
        help: "解压后运行 `sh install.sh`，按当前用户安装；没有屏幕的电脑用 `lumi --cli`（见 [docs/CLI.md]({blob}/docs/CLI.md)）。",
    },
    Download {
        system: "iPhone / iPad",
        file: "Lumi-iOS-{v}-unsigned.ipa",
        kind: "IPA",
        runs_on: "iOS 17+",
        color: "0a84ff",
        logo: "?logo=apple&logoColor=white",
        help: "测试版，还没有在真机上验证过。安装包没有签名，要用自己的 Apple ID 签名安装，见 [步骤]({blob}/ios/README.md)。",
    },
    Download {
        system: "鸿蒙",
        file: "Lumi-HarmonyOS-{v}-unsigned.hap",
        kind: "HAP",
        runs_on: "ARM64",
        color: "cf0a2c",
        logo: "?logo=harmonyos&logoColor=white",
        help: "测试版，还没有在真机上验证过。HarmonyOS 5.0 及以上的手机、平板和电脑；安装包没有签名，要用自己的华为账号签名安装，见 [步骤]({blob}/harmony/README.md)。",
    },
];

/// A text in the address of a shields.io badge, where - and _ mean something.
fn badge_text(text: &str) -> String {
    let mut out = String::new();
    for b in text.replace('-', "--").replace('_', "__").replace(' ', "_").bytes() {
        if b.is_ascii_alphanumeric() || b"-_.".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub struct Page {
    pub text: String,
    /// The files that belong to the release.
    pub files: Vec<String>,
    /// The systems no file was found for.
    pub missing: Vec<&'static str>,
}

/// The page for version `v` (as in the file names, e.g. 1.2.0-Beta4) with the files in `folder`.
pub fn page(v: &str, news: &str, folder: &Path) -> Res<Page> {
    let blob = format!("https://github.com/{REPO}/blob/main");
    let mut rows = String::new();
    let mut help = String::new();
    let mut links = String::new();
    let mut files = vec![];
    let mut missing = vec![];
    for d in &DOWNLOADS {
        let file = d.file.replace("{v}", v);
        if !folder.join(&file).is_file() {
            missing.push(d.system);
            continue;
        }
        rows.push_str(&format!(
            "| {} | [![{} {}][{n}]][{kind}] |\n",
            d.system,
            d.kind,
            d.runs_on,
            n = files.len() + 1,
            kind = d.kind,
        ));
        links.push_str(&format!(
            "[{n}]: https://img.shields.io/badge/{a}-{b}-{color}{logo}\n[{kind}]: https://github.com/{REPO}/releases/download/v{v}/{file}\n",
            n = files.len() + 1,
            kind = d.kind,
            a = badge_text(d.kind),
            b = badge_text(d.runs_on),
            color = d.color,
            logo = d.logo,
        ));
        help.push_str(&format!("- **{}**：{}\n", d.system, d.help.replace("{blob}", &blob)));
        files.push(file);
    }
    if files.is_empty() {
        return Err(format!("{} 里没有 {v} 的安装文件", folder.display()));
    }
    let text = format!(
        "**Lumi 课光 {name}**\n\n{news}\n\n### 按系统下载\n\n| 系统 | 下载 |\n| --- | --- |\n{rows}\n{help}\n本软件与任何课程平台官方都没有关联，使用前请阅读应用里的免责声明。\n\n{links}",
        name = xxt_core::display_version(v),
        news = news.trim(),
    );
    Ok(Page { text, files, missing })
}

/// The command that puts the page and its files on GitHub (a beta as a pre-release: the apps only
/// look at the latest full release).
pub fn publish(v: &str, page: &Path, folder: &Path, files: &[String]) -> String {
    let mut line = format!(
        "gh release create v{v} -R {REPO} --title \"Lumi 课光 {}\" --notes-file \"{}\"",
        xxt_core::display_version(v),
        page.display()
    );
    if v.contains('-') {
        line.push_str(" --prerelease");
    }
    for f in files {
        line.push_str(&format!(" \"{}\"", folder.join(f).display()));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_beta_is_published_as_a_pre_release() {
        let line = |v| publish(v, Path::new("notes.md"), Path::new("dist"), &["a.exe".into()]);
        assert!(line("1.2.0-Beta4").contains(" --prerelease \""));
        assert!(!line("1.2.0").contains("--prerelease"));
        assert!(line("1.2.0").starts_with("gh release create v1.2.0 -R Kerxs/Lumi --title \"Lumi 课光 1.2.0\""));
    }

    fn folder(files: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for f in files {
            std::fs::write(dir.path().join(f), b"x").unwrap();
        }
        dir
    }

    #[test]
    fn every_file_there_is_a_badge_that_links_to_it() {
        let dir = folder(&["Lumi-Setup-1.2.0-Beta4.exe", "Lumi-Android-1.2.0-Beta4.apk", "Lumi-Setup-1.1.1.exe"]);
        let p = page("1.2.0-Beta4", "- 解决了一些已知问题。\n", dir.path()).unwrap();
        assert!(
            p.text
                .starts_with("**Lumi 课光 1.2.0 Beta4**\n\n- 解决了一些已知问题。\n\n### 按系统下载\n"),
            "{}",
            p.text
        );
        assert!(
            p.text
                .contains("| Android | [![APK ARM64 · x64][1]][APK] |\n| Windows | [![Setup x64][2]][Setup] |\n"),
            "{}",
            p.text
        );
        assert!(p.text.ends_with(
            "[2]: https://img.shields.io/badge/Setup-x64-2d7d9a\n[Setup]: https://github.com/Kerxs/Lumi/releases/download/v1.2.0-Beta4/Lumi-Setup-1.2.0-Beta4.exe\n"
        ), "{}", p.text);
        assert!(p.text.contains(
            "\n\n[1]: https://img.shields.io/badge/APK-ARM64_%C2%B7_x64-1f883d?logo=android&logoColor=3DDC84\n[APK]: https://github.com/Kerxs/Lumi/releases/download/v1.2.0-Beta4/Lumi-Android-1.2.0-Beta4.apk\n"
        ), "{}", p.text);
        // what the apps show of it
        assert_eq!(xxt_core::release::news(&p.text), "• 解决了一些已知问题。");
        assert_eq!(p.files, ["Lumi-Android-1.2.0-Beta4.apk", "Lumi-Setup-1.2.0-Beta4.exe"]);
        assert_eq!(p.missing, ["macOS", "Linux", "iPhone / iPad", "鸿蒙"]);
        for absent in ["macOS", "Linux", "tar.xz", "1.1.1"] {
            assert!(!p.text.contains(absent), "{absent}: {}", p.text);
        }
    }

    #[test]
    fn a_page_without_files_is_refused() {
        let dir = folder(&["Lumi-Setup-1.1.1.exe"]);
        assert!(page("1.2.0", "新", dir.path()).is_err());
    }

    /// The apps pick their update by these names, and GitHub drops other characters from them.
    #[test]
    fn file_names_are_ascii() {
        for d in &DOWNLOADS {
            assert!(d.file.is_ascii() && d.file.contains("{v}"), "{}", d.file);
        }
        assert_eq!(badge_text("a-b_c d+"), "a--b__c_d%2B");
    }
}
