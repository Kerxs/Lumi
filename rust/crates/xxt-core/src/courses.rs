//! 识别课程: log in with the saved account and read the course list.

use crate::answer::Tiku;
use crate::chaoxing::{Account, Chaoxing, Options};
use crate::util::get_str;
use serde_json::{json, Value};
use std::path::Path;

pub const COURSE_KEYS: [&str; 5] = ["courseId", "clazzId", "title", "teacher", "desc"];

/// {"ok": true, "courses": [...]} or {"ok": false, "error": "...", "code": n}
/// (code 3 = account not filled in, 1 = login / network failure).
pub fn list_courses(config: &Path) -> Value {
    #[cfg(feature = "promo")]
    if crate::promo::active() {
        return crate::promo::list_courses();
    }
    let ini = crate::run::load_config(config);
    crate::run::register_config_secrets(&ini);
    let use_cookies = ini.get_bool("common", "use_cookies", false);
    let username = ini.get_or("common", "username", "").trim().to_string();
    let password = ini.get_or("common", "password", "").trim().to_string();
    if !use_cookies && (username.is_empty() || password.is_empty() || username.eq_ignore_ascii_case("xxx")) {
        return json!({"ok": false, "error": crate::settings::ACCOUNT_MISSING, "code": 3});
    }
    let cx = Chaoxing::new(Account { username, password }, Tiku::dummy(), Options::default());
    match cx.login(use_cookies) {
        Ok(Ok(_)) => {}
        Ok(Err(msg)) => {
            let m = if msg.is_empty() { "未知原因".to_string() } else { msg };
            return json!({"ok": false, "error": format!("登录失败：{m}"), "code": 1});
        }
        Err(e) => return json!({"ok": false, "error": format!("{}: {}", e.kind(), e), "code": 1}),
    }
    match cx.get_course_list() {
        Ok(list) if list.is_empty() => {
            json!({"ok": false, "error": crate::chaoxing::no_courses_reason(cx.closed_courses()), "code": 1})
        }
        Ok(list) => {
            let courses: Vec<Value> = list
                .iter()
                .map(|c| Value::Object(COURSE_KEYS.iter().map(|k| (k.to_string(), json!(get_str(c, k)))).collect()))
                .collect();
            json!({"ok": true, "courses": courses})
        }
        Err(e) => json!({"ok": false, "error": format!("{}: {}", e.kind(), e), "code": 1}),
    }
}

#[cfg(test)]
mod tests {
    //! Without an account the window is told to fill one in (code 3)
    //! before anything is sent to 超星.
    use super::*;

    #[test]
    fn missing_account_is_code_3() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.ini");
        for text in [
            "[common]
use_cookies = false
username =
password =
",
            "[common]
username = xxx
password = xxx
",
            "[common]
username = 13800000000
password =
",
            "",
        ] {
            std::fs::write(&path, text).unwrap();
            let r = list_courses(&path);
            assert_eq!(r["ok"], false, "{text}");
            assert_eq!(r["code"], 3, "{text}");
            assert_eq!(r["error"], crate::settings::ACCOUNT_MISSING);
        }
    }
}
