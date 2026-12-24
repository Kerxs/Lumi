//! The settings form, ready to draw: which fields show now, the answer sources in their order, the
//! AI services with their names. The rules are the core's (`schema`, `cloudmodels`,
//! `aiproviders`); the apps only draw rows and send back values.

use serde_json::{json, Map, Value};
use xxt_core::schema::{self, Values};
use xxt_core::{aiproviders, cloudmodels};
use xxtplus::bridge;

pub const DISCLAIMER: &str = "1. 本软件基于开源项目 Samueli924/chaoxing，遵循 GPL-3.0 协议，仅供学习交流使用，禁止用于任何盈利用途，修改或衍生版本必须同样开源。\n\
2. 本软件与任何课程平台官方都没有关联，不代表其立场。\n\
3. 使用自动化工具可能违反课程平台的用户协议及所在学校的课程或学术诚信规定，可能导致账号受限、封禁或成绩作废。是否使用、如何使用由你自行判断，相关后果由你自行承担。\n\
4. 账号、密码、API Key 和 cookies 加密保存在本应用的私有目录（密钥由系统密钥库保管），请保管好设备，不要在他人的设备上使用。\n\
5. 本软件按“现状”提供，不对运行结果、答题正确率或任何直接、间接损失作任何保证或承担责任。\n\
6. 他人或组织使用本软件进行的任何违法违规行为，与作者无关。";

fn letters(s: &str) -> Vec<char> {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// How much of the statement is written out (blanks do not count): `{"done", "total", "ok"}`.
pub fn disclaimer_typed(typed: &str) -> String {
    let (want, got) = (letters(DISCLAIMER), letters(typed));
    json!({"done": got.len().min(want.len()), "total": want.len(), "ok": want == got}).to_string()
}

pub fn values(text: &str) -> Values {
    let v: Map<String, Value> = serde_json::from_str(text).unwrap_or_default();
    v.into_iter().map(|(k, v)| (k, schema::normalize(&v))).collect()
}

fn get<'a>(values: &'a Values, key: &str) -> &'a str {
    values.get(key).map(String::as_str).unwrap_or("")
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

/// The core's phone texts, for apps that also run on tablets and computers.
fn any_device(hint: &str) -> String {
    hint.replace("手机要能访问到", "这台设备要能访问到")
}

fn picked(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

/// 答题方式: the mode, and the sources to pick with their place in the order (0: not picked).
fn providers_field(f: &mut Map<String, Value>, value: &str) {
    let mode = schema::answer_mode(value);
    let chosen = picked(value);
    let options = f.get("options").and_then(Value::as_array).cloned().unwrap_or_default();
    let choices: Vec<Value> = options
        .iter()
        .filter(|o| mode == "both" || text(o, "kind") == mode)
        .filter(|o| o["legacy"] != true || chosen.iter().any(|c| c == text(o, "value")))
        .map(|o| {
            let order = chosen.iter().position(|c| c == text(o, "value")).map_or(0, |i| i + 1);
            json!({"value": o["value"], "label": o["label"], "hint": o["hint"], "order": order})
        })
        .collect();
    // AI alone: the mode says it all, there is nothing to tick
    let only_ai = mode == "ai" && choices.len() == 1 && choices[0]["order"] != 0;
    f.insert("mode".into(), json!(mode));
    f.insert("choices".into(), if only_ai { json!([]) } else { json!(choices) });
}

fn field(f: &Value, values: &Values) -> Option<Value> {
    if text(f, "type") == "hidden" || !schema::shown(&f["show"], values) {
        return None;
    }
    let mut out = f.as_object()?.clone();
    out.remove("show");
    let value = values.get(text(f, "id")).cloned().unwrap_or_else(|| text(f, "default").to_string());
    out.insert("hint".into(), json!(any_device(text(f, "hint"))));
    if text(f, "id") == "common.hot_update" {
        // no programs are downloaded here (hotpatch.rs), only values, and those are used at once
        out.insert(
            "hint".into(),
            json!("小修复不用重装：打开应用时检查，更新的是读取超星页面用的规则，马上生效"),
        );
    }
    if text(f, "type") == "providers" {
        providers_field(&mut out, &value);
    }
    if text(f, "type") == "choice" {
        let options = f["options"].as_array().cloned().unwrap_or_default();
        if let Some(h) = options.iter().find(|o| text(o, "value") == value).map(|o| text(o, "hint")) {
            if !h.is_empty() {
                out.insert("hint".into(), json!(h));
            }
        }
    }
    out.insert("value".into(), json!(value));
    Some(Value::Object(out))
}

fn fields(list: &Value, values: &Values) -> Vec<Value> {
    list.as_array().into_iter().flatten().filter_map(|f| field(f, values)).collect()
}

fn service_name(endpoint: &str, custom: &str) -> String {
    cloudmodels::identify(endpoint, custom)
}

fn backups(values: &Values) -> Vec<Value> {
    aiproviders::parse(get(values, aiproviders::FIELD))
        .iter()
        .map(|b| {
            json!({"endpoint": b.endpoint, "key": b.key, "model": b.model,
                "name": service_name(&b.endpoint, get(values, cloudmodels::CUSTOM_KEY)),
                "problem": aiproviders::problem(&b.endpoint, &b.key, &b.model, true)})
        })
        .collect()
}

/// The services to choose from: 国内 / 海外 / 自定义.
fn regions(values: &Values) -> Vec<Value> {
    let all = cloudmodels::public_providers();
    let mut out: Vec<Value> = cloudmodels::regions()
        .iter()
        .map(|r| {
            let services: Vec<Value> = all
                .iter()
                .filter(|p| p["region"] == r["id"])
                .map(|p| json!({"name": p["name"], "endpoint": p["endpoint"], "custom": false}))
                .collect();
            json!({"id": r["id"], "label": text(r, "label").split('（').next(), "services": services})
        })
        .collect();
    let own: Vec<Value> = cloudmodels::parse_custom(get(values, cloudmodels::CUSTOM_KEY))
        .iter()
        .map(|c| json!({"name": c.name, "endpoint": c.endpoint, "custom": true}))
        .collect();
    out.push(json!({"id": "custom", "label": "自定义服务", "services": own}));
    out
}

fn summaries(groups: &[Value], values: &Values) -> Value {
    let on = |id: &str| get(values, id) != "false";
    let mut auto = vec!["视频", "章节检测"];
    if on("common.auto_documents") {
        auto.push("课件");
    }
    if on("common.auto_homework") {
        auto.push(if on("common.homework_submit") {
            "作业"
        } else {
            "作业（只保存）"
        });
    }
    let cover = get(values, "tiku.cover_rate").parse::<f64>().unwrap_or(0.75);
    let push = groups
        .iter()
        .flat_map(|g| g["fields"].as_array().into_iter().flatten())
        .find(|f| f["id"] == "notification.provider")
        .and_then(|f| {
            let v = text(f, "value");
            f["options"]
                .as_array()?
                .iter()
                .find(|o| text(o, "value") == v)
                .map(|o| text(o, "label").to_string())
        });
    json!({
        "account": if get(values, "common.use_cookies") == "true" { "cookies 登录" }
            else if get(values, "common.username").is_empty() { "未填写" } else { get(values, "common.username") },
        "auto": auto.join("、"),
        "tiku": match schema::answer_mode(get(values, "tiku.provider")) {
            "tiku" => "题库", "ai" => "AI 大模型", "both" => "题库 + AI", _ => "不查找" },
        "answer": if on("tiku.submit") { format!("覆盖率 {:.0}% 时提交", cover * 100.0) } else { "只保存不提交".into() },
        "notify": push.filter(|p| !p.is_empty()).unwrap_or_else(|| "不推送".into()),
    })
}

/// Everything the settings pages show for these values (JSON in and out).
pub fn form(values_json: &str) -> String {
    let values = values(values_json);
    let schema: Value = serde_json::from_str(&bridge::settings_schema()).unwrap_or_default();
    let groups: Vec<Value> = schema["groups"]
        .as_array()
        .into_iter()
        .flatten()
        // 屏幕读题: no app may read another one's screen here
        .filter(|g| g["id"] != "screen")
        .map(|g| json!({"id": g["id"], "title": g["title"], "subtitle": g["subtitle"], "fields": fields(&g["fields"], &values)}))
        .collect();
    let endpoint = cloudmodels::normalize_endpoint(get(&values, "tiku.endpoint"));
    let console = cloudmodels::public_providers()
        .iter()
        .find(|p| text(p, "endpoint") == endpoint)
        .map(|p| text(p, "console").to_string())
        .unwrap_or_default();
    json!({
        "basic": fields(&schema["basic"], &values),
        "summaries": summaries(&groups, &values),
        "groups": groups,
        "service": {"endpoint": endpoint, "name": service_name(&endpoint, get(&values, cloudmodels::CUSTOM_KEY)), "console": console},
        "regions": regions(&values),
        "backups": backups(&values),
        "canAddBackup": aiproviders::parse(get(&values, aiproviders::FIELD)).len() < aiproviders::MAX_BACKUPS,
    })
    .to_string()
}

/// Tick or untick one answer source; 题库 stay before AI.
pub fn toggle_provider(current: &str, value: &str) -> String {
    let mut list = picked(current);
    match list.iter().position(|p| p == value) {
        Some(i) => {
            list.remove(i);
        }
        None => list.push(value.to_string()),
    }
    schema::order_providers(&list)
}

fn index(text: &str) -> i64 {
    text.trim().parse().unwrap_or(-1)
}

/// Add (index -1) or change a backup service: `{"error", "value"}`.
pub fn save_backup(list: &str, i: &str, endpoint: &str, key: &str, model: &str) -> String {
    let error = aiproviders::problem(endpoint, key, model, true);
    let value = if error.is_empty() {
        aiproviders::dump(&aiproviders::save(list, index(i), endpoint, key, model))
    } else {
        list.to_string()
    };
    json!({"error": error, "value": value}).to_string()
}

pub fn remove_backup(list: &str, i: &str) -> String {
    aiproviders::dump(&aiproviders::remove(list, index(i)))
}

pub fn move_backup(list: &str, i: &str, delta: &str) -> String {
    aiproviders::dump(&aiproviders::move_entry(list, index(i), delta.trim().parse().unwrap_or(0)))
}

/// Backup `i` becomes the first choice and the first choice takes its place.
pub fn promote_backup(list: &str, i: &str, endpoint: &str, key: &str, model: &str) -> String {
    let primary = aiproviders::Profile {
        endpoint: endpoint.into(),
        key: key.into(),
        model: model.into(),
    };
    let (first, rest) = aiproviders::promote(list, index(i), &primary);
    json!({"endpoint": first.endpoint, "key": first.key, "model": first.model, "value": aiproviders::dump(&rest)}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(form: &Value, group: &str) -> Vec<String> {
        let g = form["groups"].as_array().unwrap().iter().find(|g| g["id"] == group).unwrap();
        g["fields"].as_array().unwrap().iter().map(|f| text(f, "id").to_string()).collect()
    }

    fn made(v: Value) -> Value {
        serde_json::from_str(&form(&v.to_string())).unwrap()
    }

    #[test]
    fn only_the_fields_that_matter_now_are_there() {
        let none = made(json!({"tiku.provider": ""}));
        assert_eq!(ids(&none, "tiku"), ["tiku.provider"]);
        assert!(none["groups"].as_array().unwrap().iter().all(|g| g["id"] != "screen"));
        let ai = made(json!({"tiku.provider": "AI", "tiku.endpoint": "https://api.deepseek.com/v1"}));
        let shown = ids(&ai, "tiku");
        assert!(shown.contains(&"tiku.key".to_string()) && shown.contains(&"tiku.ai_mode".to_string()));
        assert!(!shown.contains(&"tiku.tokens".to_string()) && !shown.contains(&"tiku.vision_key".to_string()));
        assert!(!ids(&made(json!({"notification.provider": "Local"})), "notify").contains(&"notification.url".to_string()));
        let cookies = made(json!({"common.use_cookies": "true"}));
        assert!(cookies["basic"].as_array().unwrap().iter().all(|f| f["id"] != "common.password"));
        assert_eq!(cookies["summaries"]["account"], "cookies 登录");
        assert!(!form("{}").contains("手机通知栏"));
    }

    #[test]
    fn answer_sources_keep_their_order() {
        let both = made(json!({"tiku.provider": "TikuGo,TikuYanxi,AI"}));
        let g = both["groups"].as_array().unwrap().iter().find(|g| g["id"] == "tiku").unwrap();
        let f = &g["fields"][0];
        assert_eq!(f["mode"], "both");
        let order = |v: &str| {
            f["choices"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["value"] == v)
                .map(|c| c["order"].clone())
        };
        assert_eq!(order("TikuGo"), Some(json!(1)));
        assert_eq!(order("AI"), Some(json!(3)));
        assert_eq!(order("TikuLike"), Some(json!(0)));
        assert_eq!(order("SiliconFlow"), None, "the old setting only where it is in use");
        assert_eq!(toggle_provider("AI", "TikuGo"), "TikuGo,AI");
        assert_eq!(toggle_provider("TikuGo,AI", "TikuGo"), "AI");
    }

    #[test]
    fn backups_are_checked_moved_and_promoted() {
        let bad: Value = serde_json::from_str(&save_backup("", "-1", "http://example.com/v1", "k", "m")).unwrap();
        assert!(!text(&bad, "error").is_empty());
        let one: Value = serde_json::from_str(&save_backup("", "-1", "https://a.example/v1", "k", "m")).unwrap();
        let two: Value = serde_json::from_str(&save_backup(text(&one, "value"), "-1", "https://b.example/v1", "k2", "m2")).unwrap();
        let list = text(&two, "value");
        assert_eq!(aiproviders::parse(&move_backup(list, "1", "-1"))[0].model, "m2");
        assert_eq!(aiproviders::parse(&remove_backup(list, "0")).len(), 1);
        let p: Value = serde_json::from_str(&promote_backup(list, "0", "https://c.example/v1", "k3", "m3")).unwrap();
        assert_eq!(p["model"], "m");
        assert_eq!(aiproviders::parse(text(&p, "value"))[0].model, "m3");
        let f = made(json!({"tiku.provider": "AI", "tiku.backup_providers": list}));
        assert_eq!(f["backups"].as_array().unwrap().len(), 2);
    }

    /// Swift and ArkTS read the form into fixed types: a missing key or another type there would
    /// leave the settings empty.
    #[test]
    fn the_apps_can_read_every_field() {
        let text = |o: &Value, keys: &[&str]| keys.iter().for_each(|k| assert!(o[*k].is_string(), "{k} in {o}"));
        let each = |v: &Value| v.as_array().cloned().unwrap_or_default();
        for provider in ["", "TikuYanxi", "TikuYanxi,AI", "AI", "TikuLike", "TikuAdapter"] {
            for push in ["", "Local", "Bark"] {
                let f = made(json!({"tiku.provider": provider, "notification.provider": push,
                    "tiku.image_mode": "transcribe", "tiku.endpoint": "https://api.deepseek.com/v1"}));
                let mut fields = each(&f["basic"]);
                for g in each(&f["groups"]) {
                    text(&g, &["id", "title", "subtitle"]);
                    fields.extend(each(&g["fields"]));
                }
                for x in &fields {
                    text(x, &["id", "type", "label", "hint", "value"]);
                    for k in ["min", "max", "decimals"] {
                        assert!(x[k].is_null() || x[k].is_number(), "{k} in {x}");
                    }
                    assert!(x["suffix"].is_null() || x["suffix"].is_string());
                    assert!(x["more"].is_null() || x["more"].is_boolean());
                    for o in [&x["options"], &x["modes"], &x["choices"]].into_iter().flat_map(each) {
                        text(&o, &["value", "label"]);
                        assert!(o["hint"].is_null() || o["hint"].is_string(), "{o}");
                    }
                }
                text(&f["summaries"], &["account", "auto", "tiku", "answer", "notify"]);
                text(&f["service"], &["name", "endpoint", "console"]);
                for r in each(&f["regions"]) {
                    text(&r, &["id", "label"]);
                    each(&r["services"]).iter().for_each(|s| text(s, &["name", "endpoint"]));
                }
            }
        }
    }

    #[test]
    fn the_statement_has_to_be_written_out() {
        let ok = |t: &str| serde_json::from_str::<Value>(&disclaimer_typed(t)).unwrap()["ok"] == true;
        assert!(ok(&DISCLAIMER.replace('\n', "  ")));
        assert!(!ok(&DISCLAIMER[..DISCLAIMER.len() - "。".len()]));
        assert!(!ok(""));
    }
}
