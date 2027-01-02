//! Which published version is newer (the update checks of every app).

/// The repository whose releases are offered as updates.
pub const REPO: &str = "Kerxs/Lumi";

pub fn parse_version(text: &str) -> Vec<u64> {
    let mut n: Vec<u64> = text
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .take(3)
        .filter_map(|s| s.parse().ok())
        .collect();
    if n.is_empty() {
        return vec![0];
    }
    n.resize(3, 0);
    n
}

/// A test build (`1.1.0-Beta1`) is older than the release of the same number, so it updates to it.
fn beta(text: &str) -> u64 {
    let lower = text.to_ascii_lowercase();
    let Some(at) = lower.find("beta") else { return u64::MAX };
    let rest = lower[at + 4..].trim_start_matches('.');
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap_or(u64::MAX)
}

pub fn is_newer(remote: &str, local: &str) -> bool {
    (parse_version(remote), beta(remote)) > (parse_version(local), beta(local))
}

/// What is new, from the text of a release page, as plain text for the update dialogs: without the
/// title (the dialog has its own), the Markdown marks and the downloads below it. Those are for the
/// web page; in the dialog they were a screen full of addresses. `news` in Updater.kt does the same.
pub fn news(page: &str) -> String {
    let mut out = String::new();
    for line in page.lines().map(str::trim_end) {
        let heading = line.starts_with('#');
        if heading && line.contains("下载") {
            break;
        }
        if out.is_empty() && (line.is_empty() || line.starts_with("**Lumi")) {
            continue;
        }
        let line = if heading { line.trim_start_matches('#').trim_start() } else { line };
        let (mark, text) = line.strip_prefix("- ").map_or(("", line), |rest| ("• ", rest));
        out.push_str(mark);
        out.push_str(&text.replace("**", "").replace('`', ""));
        out.push('\n');
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dialogs showed the whole page: its table of badges came out as a screen full of addresses.
    #[test]
    fn the_dialog_gets_what_is_new_and_no_downloads() {
        let page = "**Lumi 课光 1.2.1**\r\n\r\n### 改进\r\n\r\n- **引导**：可以一键填写，见 `设置`。\r\n\r\n### 修复\r\n\r\n- 下载不再中断。\r\n\r\n\
                    ### 按系统下载\r\n\r\n| 系统 | 下载 |\r\n| --- | --- |\r\n| Android | [![APK](https://img.shields.io/x)](https://github.com/y) |\r\n";
        assert_eq!(news(page), "改进\n\n• 引导：可以一键填写，见 设置。\n\n修复\n\n• 下载不再中断。");
        assert_eq!(news("**Lumi 课光 1.1.1**\n\n- 修复\n\n### 下载\n| 文件 | 说明 |"), "• 修复");
        assert_eq!(news("- x"), "• x");
        assert_eq!(news("### 按系统下载\n| a |"), "");
        assert_eq!(news(""), "");
    }

    #[test]
    fn test_builds_are_older_than_their_release() {
        assert!(is_newer("v1.0.1", "1.0.0"));
        assert!(!is_newer("1.0.1", "1.0.1"));
        assert!(is_newer("1.1", "1.0.9"));
        assert!(is_newer("v1.1.0", "1.1.0-Beta1"));
        assert!(is_newer("1.1.0-Beta2", "1.1.0-Beta1"));
        assert!(is_newer("1.1.0-beta.10", "1.1.0-Beta2"));
        assert!(!is_newer("1.1.0-Beta1", "1.1.0"));
        assert!(is_newer("1.1.0-Beta1", "1.0.2"));
        assert_eq!(parse_version("x"), vec![0]);
    }
}
