//! Checks before 开始运行 and in the first-run guide (core/settings.py), same wording on both apps.
//! `values` uses the schema ids plus common.username / common.password / common.use_cookies.

use crate::schema::{self, Values};
use std::path::Path;

pub const ACCOUNT_MISSING: &str = "还没有填写账号和密码";
pub const ACCOUNT_HINT: &str = "请在设置中填写账号和密码，或开启 cookies 登录";
pub const COOKIES_MISSING: &str = "开启了 cookies 登录，但还没有 cookies.txt";
pub const CLOUD_PROVIDER_MISSING: &str = "答题方式用到了 AI，请先选择模型服务商";
pub const AI_KEY_MISSING: &str = "答题方式用到了 AI，但还没填写 API Key";

fn on(v: &str) -> bool {
    matches!(v.trim().to_lowercase().as_str(), "true" | "1" | "yes" | "on")
}

fn g(values: &Values, k: &str) -> String {
    values.get(k).cloned().unwrap_or_default()
}

/// "" when the account (or cookies login) is usable.
pub fn account_problem(values: &Values, data_dir: Option<&Path>) -> String {
    if on(&g(values, "common.use_cookies")) {
        if data_dir.is_some_and(|d| !d.join("cookies.txt").exists()) {
            return COOKIES_MISSING.into();
        }
        return String::new();
    }
    if g(values, "common.username").trim().is_empty() || g(values, "common.password").is_empty() {
        return format!("{ACCOUNT_MISSING}。{ACCOUNT_HINT}");
    }
    String::new()
}

/// The phone: a built-in company, a saved 自定义服务商, or a LAN model service.
fn phone_ai_problem(values: &Values) -> String {
    if !g(values, "tiku.provider").split(',').any(|p| p.trim() == "AI") {
        return String::new();
    }
    let endpoint = g(values, "tiku.endpoint");
    let lan = crate::aichat::is_lan(&endpoint);
    let listed = crate::cloudmodels::is_listed(&endpoint, &g(values, crate::cloudmodels::CUSTOM_KEY));
    if (!listed && !lan) || crate::cloudmodels::is_local(&endpoint) {
        return CLOUD_PROVIDER_MISSING.into();
    }
    if g(values, "tiku.key").trim().is_empty() && !lan {
        return AI_KEY_MISSING.into();
    }
    crate::aiproviders::list_problem(&g(values, "tiku.backup_providers"), true)
}

/// Why 开始运行 cannot start yet ("" = can start). `phone`: the Android app.
pub fn start_problem(values: &Values, data_dir: Option<&Path>, phone: bool) -> String {
    let p = account_problem(values, data_dir);
    if !p.is_empty() {
        return p;
    }
    if phone {
        let p = phone_ai_problem(values);
        if !p.is_empty() {
            return p;
        }
    }
    schema::ai_config_problem(values)
}

/// The guide's 答题来源 step: also requires the 题库 token / address.
pub fn guide_problem(values: &Values, phone: bool) -> String {
    if phone {
        let p = phone_ai_problem(values);
        if !p.is_empty() {
            return p;
        }
    }
    schema::answer_setup_problem(values)
}

/// Settings entries that need the user's attention, by menu id ("account", "tiku", "notify"),
/// for the red dots on the settings menu (both apps); the 设置 tab shows one when any is listed.
/// Only what would stop a run or make a chosen feature do nothing.
pub fn section_alerts(values: &Values, data_dir: Option<&Path>, phone: bool) -> Vec<&'static str> {
    let mut out = Vec::new();
    if !account_problem(values, data_dir).is_empty() {
        out.push("account");
    }
    if (phone && !phone_ai_problem(values).is_empty()) || !schema::ai_config_problem(values).is_empty() {
        out.push("tiku");
    }
    // An empty address means "not pushing" (the template's default is ServerChan with no
    // address, so most people have exactly that): only an address that cannot work is flagged.
    let provider = g(values, "notification.provider");
    let url = g(values, "notification.url");
    let url = url.trim().to_lowercase();
    let remote = matches!(provider.trim(), "ServerChan" | "Qmsg" | "Bark" | "Telegram");
    if remote
        && !url.is_empty()
        && (!(url.starts_with("http://") || url.starts_with("https://"))
            || (provider.trim() == "Telegram" && g(values, "notification.tg_chat_id").trim().is_empty()))
    {
        out.push("notify");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_alerts_point_at_the_entry_to_fix() {
        let mut v = Values::new();
        assert_eq!(section_alerts(&v, None, false), vec!["account"]);
        v.insert("common.username".into(), "u".into());
        v.insert("common.password".into(), "p".into());
        assert!(section_alerts(&v, None, false).is_empty());
        v.insert("tiku.provider".into(), "AI".into());
        assert_eq!(section_alerts(&v, None, false), vec!["tiku"]);
        v.insert("tiku.endpoint".into(), "https://api.deepseek.com/v1".into());
        v.insert("tiku.model".into(), "deepseek-chat".into());
        v.insert("tiku.key".into(), "sk-test".into());
        assert!(section_alerts(&v, None, false).is_empty());
        // the phone also needs a listed provider: a made-up address is flagged there only
        v.insert("tiku.endpoint".into(), "https://example.invalid/v1".into());
        assert!(section_alerts(&v, None, false).is_empty());
        assert_eq!(section_alerts(&v, None, true), vec!["tiku"]);
        v.insert("tiku.endpoint".into(), "https://api.deepseek.com/v1".into());
        // the template's default: ServerChan with no address = not pushing, no dot
        v.insert("notification.provider".into(), "ServerChan".into());
        assert!(section_alerts(&v, None, false).is_empty());
        v.insert("notification.provider".into(), "Bark".into());
        v.insert("notification.url".into(), "api.day.app/x".into());
        assert_eq!(section_alerts(&v, None, false), vec!["notify"], "an address that is not a link");
        v.insert("notification.url".into(), "https://api.day.app/x".into());
        assert!(section_alerts(&v, None, false).is_empty());
        v.insert("notification.provider".into(), "Telegram".into());
        assert_eq!(section_alerts(&v, None, false), vec!["notify"], "Telegram also needs a chat id");
        v.insert("notification.tg_chat_id".into(), "1".into());
        assert!(section_alerts(&v, None, false).is_empty());
        // the phone's own notifications need nothing
        v.insert("notification.provider".into(), "Local".into());
        v.insert("notification.url".into(), String::new());
        assert!(section_alerts(&v, None, true).is_empty());
        // cookies login without cookies.txt
        let d = tempfile::tempdir().unwrap();
        v.insert("common.use_cookies".into(), "true".into());
        assert_eq!(section_alerts(&v, Some(d.path()), false), vec!["account"]);
    }

    fn v(items: &[(&str, &str)]) -> Values {
        items.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn checks() {
        assert!(start_problem(&v(&[]), None, false).starts_with(ACCOUNT_MISSING));
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            start_problem(&v(&[("common.use_cookies", "true")]), Some(dir.path()), false),
            COOKIES_MISSING
        );
        let mut x = v(&[("common.username", "u"), ("common.password", "p"), ("tiku.provider", "AI")]);
        x.insert("tiku.endpoint".into(), "https://unknown.example.com/v1".into());
        assert_eq!(start_problem(&x, None, true), CLOUD_PROVIDER_MISSING);
        x.insert("tiku.endpoint".into(), "https://api.deepseek.com/v1".into());
        assert_eq!(start_problem(&x, None, true), AI_KEY_MISSING);
        x.insert("tiku.endpoint".into(), "http://192.168.1.5:8080/v1".into());
        x.insert("tiku.model".into(), "qwen".into());
        assert_eq!(start_problem(&x, None, true), "");
        assert_eq!(
            guide_problem(&v(&[("tiku.provider", "TikuGo")]), false),
            "选择了 GO 题，但还没填写授权码"
        );
    }
}
