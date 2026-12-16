//! 反馈问题: the text put into a new GitHub issue (the user reads it first and submits it there).
//! What helps to find a problem: the version with its hot fix, the system, the settings that change
//! what a run does, and — unless the user leaves them out — the warnings and errors of the latest
//! run log. Never the account, password, API keys, proxy or push address; the log lines are the
//! ones `log.rs` already wrote with those hidden, and are redacted once more here.

use crate::schema::Values;
use std::path::Path;

/// At most this many warning / error lines of the latest run log.
pub const LOG_LINES: usize = 40;

/// The issue title: the first line of what the user wrote (at most 40 characters), or 问题反馈.
pub fn title(description: &str) -> String {
    let first = description.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    if first.is_empty() {
        return "问题反馈".into();
    }
    let mut t: String = first.chars().take(40).collect();
    if first.chars().count() > 40 {
        t.push('…');
    }
    t
}

/// The issue body. `description`: what the user wrote; `version`: what the app shows
/// (`Version 1.1.0-Hotfix 0.0.1`).
pub fn report(data_dir: &Path, values: &Values, description: &str, version: &str, with_log: bool) -> String {
    let description = description.trim();
    let mut out = vec![
        "### 问题描述".to_string(),
        String::new(),
        if description.is_empty() {
            "（遇到了什么问题，在哪一步，原本希望怎样）".into()
        } else {
            description.to_string()
        },
        String::new(),
        "### 运行环境".into(),
        String::new(),
        format!("- 版本：{version}"),
        format!("- 系统：{}", crate::telemetry::platform()),
        String::new(),
        "### 相关设置".into(),
        String::new(),
    ];
    out.extend(settings_lines(values).into_iter().map(|l| format!("- {l}")));
    if with_log {
        out.push(String::new());
        out.push("### 最近一次运行的警告和错误".into());
        out.push(String::new());
        match latest_problems(data_dir) {
            Some(lines) if !lines.is_empty() => {
                out.push("```text".into());
                out.extend(lines);
                out.push("```".into());
            }
            Some(_) => out.push("（最近一次运行没有警告和错误）".into()),
            None => out.push("（还没有运行日志）".into()),
        }
    }
    out.push(String::new());
    out.push("（由 Lumi 课光生成：不含账号、密码和 API Key。）".into());
    out.join("\n")
}

fn get<'a>(values: &'a Values, key: &str) -> &'a str {
    values.get(key).map(|s| s.trim()).unwrap_or("")
}

fn on(values: &Values, key: &str) -> bool {
    matches!(get(values, key).to_lowercase().as_str(), "true" | "1" | "yes" | "on")
}

fn yn(b: bool) -> &'static str {
    if b {
        "开"
    } else {
        "关"
    }
}

/// The labels of the picked answer sources (`TikuYanxi,AI` → 言溪题库、AI 大模型).
fn sources(values: &Values) -> String {
    let options = crate::schema::groups()
        .iter()
        .flat_map(|g| g["fields"].as_array().cloned().unwrap_or_default())
        .find(|f| f["id"] == "tiku.provider")
        .and_then(|f| f["options"].as_array().cloned())
        .unwrap_or_default();
    let picked: Vec<String> = get(values, "tiku.provider")
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| {
            options
                .iter()
                .find(|o| o["value"] == p)
                .and_then(|o| o["label"].as_str())
                .unwrap_or(p)
                .to_string()
        })
        .collect();
    if picked.is_empty() {
        "不查找".into()
    } else {
        picked.join("、")
    }
}

fn settings_lines(values: &Values) -> Vec<String> {
    let mut v = vec![format!("答题方式：{}", sources(values))];
    if crate::schema::answer_mode(get(values, "tiku.provider")) != "none"
        && get(values, "tiku.provider").split(',').any(|p| p.trim() == "AI")
    {
        let custom = get(values, "tiku.custom_providers");
        let service = crate::cloudmodels::identify(get(values, "tiku.endpoint"), custom);
        let mode = crate::answer::AiMode::parse(get(values, "tiku.ai_mode"));
        let model = get(values, "tiku.model");
        v.push(format!(
            "AI：{} · {} · {}",
            if service.is_empty() {
                "未选服务商".to_string()
            } else {
                service
            },
            if model.is_empty() { "未填模型" } else { model },
            mode.label()
        ));
        v.push(format!(
            "备用服务商：{} 个；多 AI 审题：{}；题目图片：{}",
            crate::aiproviders::parse(get(values, "tiku.backup_providers")).len(),
            yn(on(values, "tiku.ai_review")),
            match get(values, "tiku.image_mode") {
                "direct" => "直接识别",
                "transcribe" => "转成文字",
                "off" => "不处理",
                _ => "自动",
            }
        ));
    }
    v.push(format!(
        "达到覆盖率时提交：{}（{}）；答错后自动重做：{}",
        yn(on(values, "tiku.submit")),
        get(values, "tiku.cover_rate"),
        yn(on(values, "common.work_redo_enabled"))
    ));
    v.push(format!(
        "自动完成：课件 {}、作业 {}（自动提交 {}）、直播 {}；同时看多个视频：{}",
        yn(on(values, "common.auto_documents")),
        yn(on(values, "common.auto_homework")),
        yn(on(values, "common.homework_submit")),
        yn(on(values, "common.auto_live")),
        yn(on(values, "common.parallel_media"))
    ));
    v.push(format!("自动热更新：{}", yn(on(values, "common.hot_update"))));
    v
}

/// The warnings and errors of the newest run log (`HH:MM:SS 级别 内容`), the last `LOG_LINES`.
/// None: no run log yet.
fn latest_problems(data_dir: &Path) -> Option<Vec<String>> {
    let newest = crate::log::log_files(data_dir)
        .into_iter()
        .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())?;
    let text = std::fs::read_to_string(&newest).ok()?;
    let mut lines: Vec<String> = text
        .lines()
        .filter_map(|line| {
            // "2026-12-16 08:21:03.123 | ERROR    | source - message"
            let mut parts = line.splitn(3, " | ");
            let (when, level, rest) = (parts.next()?, parts.next()?.trim(), parts.next()?);
            if !["WARNING", "ERROR", "CRITICAL"].contains(&level) {
                return None;
            }
            let time = when.split(' ').nth(1).unwrap_or(when).split('.').next().unwrap_or("");
            let message = rest.split_once(" - ").map_or(rest, |(_, m)| m);
            Some(format!("{time} {level} {}", crate::log::redact(message)))
        })
        .collect();
    if lines.len() > LOG_LINES {
        lines.drain(..lines.len() - LOG_LINES);
    }
    Some(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(pairs: &[(&str, &str)]) -> Values {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn report_has_version_settings_and_the_latest_problems_but_no_secrets() {
        // a secret the log writer missed (written before it was known) is hidden here
        crate::log::register_secret("feedback-test-hunter2");
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("chaoxing_old.log");
        std::fs::write(&old, "2026-12-15 10:00:00.000 | ERROR    | x - 旧的错误\n").unwrap();
        // the newest log: only its warnings and errors, time and level kept
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(
            dir.path().join("chaoxing_new.log"),
            "2026-12-16 08:00:00.000 | INFO     | run - 开始\n\
             2026-12-16 08:00:01.500 | WARNING  | answer - AI 超时，换下一个服务商\n\
             2026-12-16 08:00:02.000 | ERROR    | run - 登录失败 feedback-test-hunter2\n",
        )
        .unwrap();
        let v = values(&[
            ("tiku.provider", "AI"),
            ("tiku.endpoint", "https://api.deepseek.com/v1"),
            ("tiku.key", "sk-secret-key"),
            ("tiku.model", "deepseek-chat"),
            ("tiku.ai_mode", "quality"),
            ("tiku.http_proxy", "http://127.0.0.1:7890"),
            ("common.username", "13800000000"),
            ("common.password", "pw-secret"),
            ("notification.url", "https://push.example/abc"),
            ("common.auto_homework", "true"),
            ("tiku.cover_rate", "0.75"),
        ]);
        let text = report(dir.path(), &v, "  视频一直不动\n第二行 ", "Version 1.1.0-Hotfix 0.0.1", true);
        for want in [
            "### 问题描述\n\n视频一直不动\n第二行\n",
            "Version 1.1.0-Hotfix 0.0.1",
            "DeepSeek · deepseek-chat · 质量（",
            "作业 开",
            "08:00:01 WARNING AI 超时，换下一个服务商",
            "08:00:02 ERROR 登录失败",
            "### 问题描述",
        ] {
            assert!(text.contains(want), "{want} missing in:\n{text}");
        }
        for never in [
            "sk-secret-key",
            "pw-secret",
            "13800000000",
            "7890",
            "push.example",
            "feedback-test-hunter2",
            "旧的错误",
            "开始",
        ] {
            assert!(!text.contains(never), "{never} leaked:\n{text}");
        }
        // left out by the user: no log section at all
        let without = report(dir.path(), &v, "", "Version 1.1.0", false);
        assert!(without.contains("（遇到了什么问题"));
        assert!(!without.contains("WARNING") && !without.contains("最近一次运行"));
        assert!(without.chars().count() < crate::telemetry::MAX_BODY);
    }

    #[test]
    fn only_the_last_lines_and_a_note_when_there_is_no_log() {
        let dir = tempfile::tempdir().unwrap();
        assert!(report(dir.path(), &Values::new(), "", "v", true).contains("还没有运行日志"));
        let log: String = (0..100)
            .map(|i| format!("2026-12-16 08:00:00.000 | ERROR    | x - 第{i}个\n"))
            .collect();
        std::fs::write(dir.path().join("chaoxing_a.log"), log).unwrap();
        let text = report(dir.path(), &Values::new(), "", "v", true);
        assert!(text.contains("第99个") && text.contains(&format!("第{}个", 100 - LOG_LINES)));
        assert!(!text.contains(&format!("第{}个", 99 - LOG_LINES)));
        assert!(text.contains("答题方式：不查找"));
    }

    #[test]
    fn title_is_the_first_line_of_the_description() {
        assert_eq!(title(""), "问题反馈");
        assert_eq!(title("\n  登录失败  \n详细"), "登录失败");
        let long = "字".repeat(50);
        assert_eq!(title(&long).chars().count(), 41);
    }
}
