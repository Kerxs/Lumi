//! AI 答题的服务商列表: the primary (`[tiku] endpoint / key / model`) plus
//! the backups in their order (`[tiku] backup_providers`, a JSON list, stored encrypted).

use serde_json::{json, Value};

pub const FIELD: &str = "tiku.backup_providers";
pub const CONFIG_KEY: &str = "backup_providers";
pub const MAX_BACKUPS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub endpoint: String,
    pub key: String,
    pub model: String,
}

impl Profile {
    pub fn to_json(&self) -> Value {
        json!({"endpoint": self.endpoint, "key": self.key, "model": self.model})
    }
    pub fn mark(&self) -> (String, String) {
        (self.endpoint.trim_end_matches('/').to_lowercase(), self.model.clone())
    }
}

fn s(v: &Value, k: &str) -> String {
    match &v[k] {
        Value::Null => String::new(),
        Value::String(x) => x.trim().to_string(),
        other => crate::util::py_str(other).trim().to_string(),
    }
}

fn clean(entry: &Value) -> Option<Profile> {
    if !entry.is_object() {
        return None;
    }
    let endpoint = s(entry, "endpoint").trim_end_matches('/').to_string();
    if endpoint.is_empty() {
        return None;
    }
    Some(Profile {
        endpoint,
        key: s(entry, "key"),
        model: s(entry, "model"),
    })
}

pub fn parse(text: &str) -> Vec<Profile> {
    let t = text.trim();
    let raw: Value = serde_json::from_str(if t.is_empty() { "[]" } else { t }).unwrap_or(Value::Null);
    raw.as_array()
        .map(|a| a.iter().filter_map(clean).take(MAX_BACKUPS).collect())
        .unwrap_or_default()
}

pub fn dump(entries: &[Profile]) -> String {
    let clean: Vec<Value> = entries
        .iter()
        .filter_map(|p| clean(&p.to_json()))
        .take(MAX_BACKUPS)
        .map(|p| p.to_json())
        .collect();
    if clean.is_empty() {
        String::new()
    } else {
        serde_json::to_string(&clean).unwrap_or_default()
    }
}

pub fn is_local(endpoint: &str) -> bool {
    crate::aichat::is_local(endpoint)
}

/// Why one service entry cannot work ("" when it looks usable). `cloud_only`: https
/// cloud services only (the phone itself accepts LAN http models too).
pub fn problem(endpoint: &str, key: &str, model: &str, cloud_only: bool) -> String {
    let e = endpoint.trim();
    let lower = e.to_lowercase();
    if e.is_empty() {
        return "还没选择服务商（接口地址）".into();
    }
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return "接口地址要以 http:// 或 https:// 开头".into();
    }
    if lower.trim_end_matches('/').ends_with("/chat/completions") {
        return "接口地址不要带 /chat/completions，填到 /v1 即可".into();
    }
    if cloud_only && (!lower.starts_with("https://") || is_local(e)) && !crate::aichat::is_lan(e) {
        return "手机上只能使用 https 开头的云端服务，或局域网里电脑上的模型".into();
    }
    if model.trim().is_empty() {
        return "还没填写模型名称".into();
    }
    if key.trim().is_empty() && !is_local(e) && !crate::aichat::is_lan(e) {
        return "还没填写 API Key".into();
    }
    String::new()
}

pub fn list_problem(text: &str, cloud_only: bool) -> String {
    for (n, p) in parse(text).iter().enumerate() {
        let r = problem(&p.endpoint, &p.key, &p.model, cloud_only);
        if !r.is_empty() {
            return format!("备用服务商 {}：{}", n + 1, r);
        }
    }
    String::new()
}

/// Every service in the order it is tried: the primary first, then the backups (no duplicates).
pub fn profiles(get: impl Fn(&str) -> String) -> Vec<Profile> {
    let primary = Profile {
        endpoint: get("endpoint").trim().to_string(),
        key: get("key").trim().to_string(),
        model: get("model").trim().to_string(),
    };
    let mut found: Vec<Profile> = Vec::new();
    for p in std::iter::once(primary.clone()).chain(parse(&get(CONFIG_KEY))) {
        if p.endpoint.is_empty() || found.iter().any(|f| f.mark() == p.mark()) {
            continue;
        }
        found.push(p);
    }
    if found.is_empty() {
        vec![primary]
    } else {
        found
    }
}

pub fn save(text: &str, index: i64, endpoint: &str, key: &str, model: &str) -> Vec<Profile> {
    let mut entries = parse(text);
    let item = Profile {
        endpoint: endpoint.trim().trim_end_matches('/').to_string(),
        key: key.trim().into(),
        model: model.trim().into(),
    };
    if index >= 0 && (index as usize) < entries.len() {
        entries[index as usize] = item;
    } else if entries.len() < MAX_BACKUPS {
        entries.push(item);
    }
    entries
}

pub fn remove(text: &str, index: i64) -> Vec<Profile> {
    let mut entries = parse(text);
    if index >= 0 && (index as usize) < entries.len() {
        entries.remove(index as usize);
    }
    entries
}

pub fn move_entry(text: &str, index: i64, delta: i64) -> Vec<Profile> {
    let mut entries = parse(text);
    let target = index + delta;
    let n = entries.len() as i64;
    if (0..n).contains(&index) && (0..n).contains(&target) {
        entries.swap(index as usize, target as usize);
    }
    entries
}

pub fn promote(text: &str, index: i64, primary: &Profile) -> (Profile, Vec<Profile>) {
    let mut entries = parse(text);
    if !(index >= 0 && (index as usize) < entries.len()) {
        return (primary.clone(), entries);
    }
    let i = index as usize;
    let chosen = entries[i].clone();
    match clean(&primary.to_json()) {
        Some(old) => entries[i] = old,
        None => {
            entries.remove(i);
        }
    }
    (chosen, entries)
}

/// 多 AI 审题 needs this many to settle a question on which the first two differ.
pub const FOR_REVIEW: usize = 3;

/// The model list, where several models of one service can be chosen: the first is the primary, the others
/// are backups with the same address and key. `action`: "" (only look), "toggle" (`arg` is added or taken
/// away), "pick" (`arg` becomes the first) or "key" (`arg` is the new API Key: it goes to those that had the
/// old one). `get` takes the ids of the form ("tiku.model"). The answer is what holds after it: `set` the
/// values to change, `models` those chosen in their order, and what to say under the list.
pub fn model_list(get: impl Fn(&str) -> String, action: &str, arg: &str, cloud_only: bool) -> Value {
    let own = |k: &str| get(&format!("tiku.{k}")).trim().to_string();
    let old = Profile {
        endpoint: own("endpoint").trim_end_matches('/').to_string(),
        key: own("key"),
        model: own("model"),
    };
    let before = parse(&own(CONFIG_KEY));
    let (mut first, mut rest) = (old.clone(), before.clone());
    let same = |p: &Profile| p.endpoint.eq_ignore_ascii_case(&old.endpoint);
    let arg = arg.trim();
    let at = rest.iter().position(|p| same(p) && p.model == arg);
    match action {
        "key" => {
            for p in rest.iter_mut().filter(|p| same(p) && p.key == old.key) {
                p.key = arg.into();
            }
            first.key = arg.into();
        }
        _ if arg.is_empty() || old.endpoint.is_empty() => {}
        "pick" if arg != first.model => {
            // one that was added changes places with the first
            match at {
                Some(i) if !first.model.is_empty() => std::mem::swap(&mut first, &mut rest[i]),
                Some(i) => first = rest.remove(i),
                None => first.model = arg.into(),
            }
        }
        "toggle" if arg == first.model => {
            // the next one of this service moves up; the only one stays
            if let Some(i) = rest.iter().position(|p| same(p) && p.model != arg) {
                first = rest.remove(i);
            }
        }
        "toggle" => match at {
            Some(i) => drop(rest.remove(i)),
            None if first.model.is_empty() => first.model = arg.into(),
            None if rest.len() < MAX_BACKUPS => rest.push(Profile {
                model: arg.into(),
                ..old.clone()
            }),
            None => {}
        },
        _ => {}
    }
    let mut set = serde_json::Map::new();
    for (k, was, is) in [("key", &old.key, &first.key), ("model", &old.model, &first.model)] {
        if was != is {
            set.insert(format!("tiku.{k}"), json!(is));
        }
    }
    if before != rest {
        set.insert(FIELD.into(), json!(dump(&rest)));
    }
    let list = dump(&rest);
    let all = profiles(|k| match k {
        "endpoint" => first.endpoint.clone(),
        "key" => first.key.clone(),
        "model" => first.model.clone(),
        _ => list.clone(),
    });
    let count = all
        .iter()
        .filter(|p| problem(&p.endpoint, &p.key, &p.model, cloud_only).is_empty())
        .count();
    let on = own("ai_review").eq_ignore_ascii_case("true");
    let note = match (on, count) {
        (true, FOR_REVIEW..) => "已启用多 AI 审题：前两个分别作答，不一致由第三个裁决".to_string(),
        (true, 2) => "已启用多 AI 审题，再添加 1 个才能裁决答案不同的题".into(),
        (true, _) => "多 AI 审题还没有生效：再添加 2 个模型".into(),
        (false, FOR_REVIEW..) => format!("已选 {count} 个，可以启用多 AI 审题（AI 费用约 2～3 倍）"),
        (false, 2) => "已选 2 个，再添加 1 个就可以启用多 AI 审题".into(),
        (false, _) => "点“添加”可以多选几个模型，选满 3 个就可以启用多 AI 审题".into(),
    };
    let chosen: Vec<&str> = all
        .iter()
        .filter(|p| same(p) && !p.model.is_empty())
        .map(|p| p.model.as_str())
        .collect();
    json!({
        "set": set,
        "models": chosen,
        "note": note,
        "canEnable": !on && count >= FOR_REVIEW,
        "full": rest.len() >= MAX_BACKUPS,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// The form's values, and what a tap in the model list makes of them.
    struct Form(HashMap<String, String>);
    impl Form {
        fn new(values: &[(&str, &str)]) -> Form {
            Form(values.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())
        }
        fn act(&mut self, action: &str, arg: &str) -> Value {
            let r = model_list(|k| self.0.get(k).cloned().unwrap_or_default(), action, arg, false);
            for (k, v) in r["set"].as_object().unwrap() {
                self.0.insert(k.clone(), v.as_str().unwrap().into());
            }
            r
        }
        fn backups(&self) -> Vec<Profile> {
            parse(self.0.get(FIELD).map(String::as_str).unwrap_or(""))
        }
    }

    #[test]
    fn three_models_of_one_service_can_review() {
        let mut f = Form::new(&[("tiku.endpoint", "https://a.example/v1/"), ("tiku.key", "k")]);
        assert_eq!(f.act("toggle", "m1")["models"], json!(["m1"]), "the first one is the primary");
        assert!(f.backups().is_empty());
        let two = f.act("toggle", "m2");
        assert_eq!(
            (two["models"].clone(), two["canEnable"].clone()),
            (json!(["m1", "m2"]), json!(false))
        );
        assert!(two["note"].as_str().unwrap().contains("再添加 1 个"));
        let three = f.act("toggle", "m3");
        assert_eq!(
            (three["models"].clone(), three["canEnable"].clone()),
            (json!(["m1", "m2", "m3"]), json!(true))
        );
        assert_eq!(
            f.backups()[1],
            p("https://a.example/v1", "k", "m3"),
            "it is asked with the same address and key"
        );
        f.0.insert("tiku.ai_review".into(), "true".into());
        assert_eq!(f.act("", "")["canEnable"], json!(false), "it is on");
        assert!(f.act("", "")["set"].as_object().unwrap().is_empty(), "looking changes nothing");
        // taken away again; the first one too, but not the last that is left
        assert_eq!(f.act("toggle", "m2")["models"], json!(["m1", "m3"]));
        assert_eq!(f.act("toggle", "m1")["models"], json!(["m3"]));
        assert_eq!(f.act("toggle", "m3")["models"], json!(["m3"]));
    }

    #[test]
    fn picking_and_a_new_key_keep_the_other_models() {
        let other = p("https://b.example/v1", "k", "m-b");
        let mut f = Form::new(&[
            ("tiku.endpoint", "https://a.example/v1"),
            ("tiku.key", "k"),
            ("tiku.model", "m1"),
            (FIELD, &dump(&[other.clone(), p("https://a.example/v1", "mine", "m9")])),
        ]);
        f.act("toggle", "m2");
        assert_eq!(f.act("pick", "m2")["models"], json!(["m2", "m9", "m1"]), "they change places");
        assert_eq!(
            f.act("pick", "m5")["models"],
            json!(["m5", "m9", "m1"]),
            "another one replaces the first"
        );
        f.act("key", "new");
        let b = f.backups();
        assert_eq!(b[0], other, "another service keeps its key");
        assert_eq!(
            (b[1].key.as_str(), b[2].key.as_str()),
            ("mine", "new"),
            "and so does a key of its own"
        );
        // no more than the list can hold
        for i in 0..20 {
            f.act("toggle", &format!("x{i}"));
        }
        assert_eq!((f.backups().len(), f.act("", "")["full"].clone()), (MAX_BACKUPS, json!(true)));
        assert_eq!(f.act("", "")["models"].as_array().unwrap()[0], "m5");
    }

    #[test]
    fn a_model_list_without_a_service_changes_nothing() {
        let mut f = Form::new(&[]);
        for a in ["toggle", "pick"] {
            assert!(f.act(a, "m")["set"].as_object().unwrap().is_empty());
        }
    }

    fn p(e: &str, k: &str, m: &str) -> Profile {
        Profile {
            endpoint: e.into(),
            key: k.into(),
            model: m.into(),
        }
    }

    fn primary() -> Profile {
        p("https://a.example/v1", "ka", "m-a")
    }
    fn b1() -> Profile {
        p("https://b.example/v1", "kb", "m-b")
    }
    fn b2() -> Profile {
        p("https://c.example/v1", "kc", "m-c")
    }

    fn conf(backups: &str) -> impl Fn(&str) -> String + '_ {
        move |k| match k {
            "endpoint" => "https://a.example/v1".into(),
            "key" => "ka".into(),
            "model" => "m-a".into(),
            CONFIG_KEY => backups.into(),
            _ => String::new(),
        }
    }

    fn models(v: &[Profile]) -> Vec<&str> {
        v.iter().map(|p| p.model.as_str()).collect()
    }

    #[test]
    fn primary_then_backups_without_duplicates() {
        let list = dump(&[b1(), primary(), b2()]);
        assert_eq!(models(&profiles(conf(&list))), ["m-a", "m-b", "m-c"]);
    }

    #[test]
    fn old_config_without_backups() {
        assert_eq!(profiles(conf("")), [primary()]);
        assert_eq!(profiles(conf("not json")), [primary()]);
    }

    #[test]
    fn editing() {
        let text = dump(&save("", -1, "https://b.example/v1/", " kb ", "m-b"));
        assert_eq!(parse(&text), [b1()]);
        let text = dump(&save(&text, -1, "https://c.example/v1", "kc", "m-c"));
        let text = dump(&move_entry(&text, 1, -1));
        assert_eq!(models(&parse(&text)), ["m-c", "m-b"]);
        let (new_primary, rest) = promote(&text, 1, &primary());
        assert_eq!(new_primary, b1());
        assert_eq!(models(&rest), ["m-c", "m-a"]);
        assert_eq!(parse(&dump(&remove(&text, 0))), [b1()]);
        // out of range changes nothing; never more than MAX_BACKUPS
        assert_eq!(models(&move_entry(&text, 0, -1)), ["m-c", "m-b"]);
        let mut t = String::new();
        for i in 0..MAX_BACKUPS + 2 {
            t = dump(&save(&t, -1, &format!("https://{i}.example/v1"), "k", "m"));
        }
        assert_eq!(parse(&t).len(), MAX_BACKUPS);
    }

    #[test]
    fn problems() {
        assert_eq!(problem("https://b.example/v1", "kb", "m-b", false), "");
        assert!(problem("https://b/v1", "k", "", false).contains("模型"));
        assert!(problem("https://b/v1", "", "m", false).contains("API Key"));
        assert_eq!(problem("http://127.0.0.1:8080/v1", "", "m", false), "");
        assert!(problem("http://127.0.0.1:8080/v1", "", "m", true).contains("https"));
        let list = serde_json::to_string(&json!([b1().to_json(), {"endpoint": "https://x/v1", "key": "k"}])).unwrap();
        assert!(list_problem(&list, false).contains("备用服务商 2"));
    }

    #[test]
    fn backups_are_encrypted_with_the_other_secrets() {
        assert!(crate::secret::is_secret("tiku", CONFIG_KEY));
    }
}
