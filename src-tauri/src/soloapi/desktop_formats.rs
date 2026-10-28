//! Pure, bounded configuration merging for the two additional desktop clients.
use serde_json::{json, Value};
use serde_yaml::{Mapping, Value as Yaml};

pub(super) const DSH_PROVIDER: &str = "soloapi-connect";
pub(super) const DSH_AUX_PROVIDER: &str = "soloapi-connect-other-protocol";
pub(super) const DSH_KEY: &str = "SOLOAPI_CONNECT_DSH_KEY";

/// DSH shares the credential store with its web profile. Restore our reference
/// without rolling back unrelated keys/OAuth records added since first import.
pub(super) fn restore_dsh_credentials(
    original: Option<&[u8]>,
    current: Option<&[u8]>,
) -> Result<Option<Vec<u8>>, String> {
    if original == current || current.is_none() {
        return Ok(original.map(<[u8]>::to_vec));
    }
    let empty = serde_yaml::to_value(json!({"version":1})).map_err(|_| "凭据恢复准备失败")?;
    let old = parse_yaml(original, empty.clone())?;
    let mut now = parse_yaml(current, empty.clone())?;
    if old["version"].as_u64() != Some(1) || now["version"].as_u64() != Some(1) {
        return Err("DSH 凭据版本已改变，未覆盖共享凭据".into());
    }
    let previous = old.get("refs").and_then(|r| r.get(DSH_KEY)).cloned();
    let map = object(&mut now)?;
    if let Some(previous) = previous {
        child(map, "refs")?.insert(Yaml::String(DSH_KEY.into()), previous);
    } else if let Some(refs) = map.get_mut("refs") {
        let refs = object(refs)?;
        refs.remove(DSH_KEY);
        if refs.is_empty() && old.get("refs").is_none() {
            map.remove("refs");
        }
    }
    if now == old {
        return Ok(original.map(<[u8]>::to_vec));
    }
    if original.is_none() && now == empty {
        return Ok(None);
    }
    serde_yaml::to_string(&now)
        .map(|s| Some(s.into_bytes()))
        .map_err(|_| "共享凭据恢复生成失败".into())
}

pub(super) fn text_model(model: &str) -> bool {
    let name = model.trim().to_ascii_lowercase();
    !name.is_empty()
        && !name.chars().any(char::is_control)
        && name.len() <= 256
        && !crate::relay::model_selection::is_image_model(&name)
        && !name.contains("embedding")
        && !(name.starts_with("gemini-")
            && (name.contains("flash-image") || name.contains("pro-image")))
        && !name.contains("imagine-video")
        && !name.starts_with("seedance")
        && !name.starts_with("tts-")
        && !name.starts_with("whisper-")
}

pub(super) fn workbuddy(
    original: Option<&[u8]>,
    model: &str,
    key: &str,
    group_name: &str,
) -> Result<Vec<u8>, String> {
    let mut root: Value = match original {
        Some(bytes) => serde_json::from_slice(bytes)
            .map_err(|_| "WorkBuddy models.json 格式有误，未修改配置")?,
        None => json!([]),
    };
    let entries = if root.is_array() {
        root.as_array_mut().expect("array checked")
    } else {
        root.as_object_mut()
            .ok_or("WorkBuddy 模型配置不是数组或对象，已停止写入")?
            .entry("models")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or("WorkBuddy models 字段格式不受支持")?
    };
    let matches: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, entry)| (entry["id"].as_str() == Some(model)).then_some(i))
        .collect();
    if matches.len() > 1 {
        return Err("WorkBuddy 中存在重复模型 ID，请先核对原配置".into());
    }
    let mut entry = matches
        .first()
        .map_or_else(|| json!({}), |i| entries[*i].clone());
    if !matches.is_empty()
        && entry["url"]
            .as_str()
            .is_none_or(|url| super::validate_origin(url).is_err())
    {
        return Err(
            "WorkBuddy 已有同名模型属于其他服务，助手不会覆盖；请先在 WorkBuddy 中处理该同名条目"
                .into(),
        );
    }
    let object = entry.as_object_mut().ok_or("已有模型条目格式不受支持")?;
    for (field, value) in json!({
        "id": model,
        "name": format!("SoloAPI · {group_name} · {model}"),
        "vendor": "SoloAPI",
        "url": "https://api.soloapi.cc/v1/chat/completions",
        "apiKey": key,
        "supportsToolCall": true,
        "useCustomProtocol": true,
        "disabled": false
    })
    .as_object()
    .expect("object")
    {
        object.insert(field.clone(), value.clone());
    }
    // Do not advertise image/thinking capabilities solely from a model's name.
    object.entry("supportsImages").or_insert(json!(false));
    if let Some(index) = matches.first() {
        entries[*index] = entry;
    } else {
        entries.push(entry);
    }
    if let Some(available) = root.get_mut("availableModels") {
        let available = available
            .as_array_mut()
            .ok_or("availableModels 格式不受支持")?;
        if !available.iter().any(|v| v.as_str() == Some(model)) {
            available.push(json!(model));
        }
    }
    serde_json::to_vec_pretty(&root).map_err(|_| "WorkBuddy 配置生成失败".into())
}

/// Import the complete selected group's text catalog. Only entries tagged by
/// this bulk importer are removed on a later group switch; other vendors remain.
pub(super) fn workbuddy_models(
    original: Option<&[u8]>,
    models: &[String],
    key: &str,
    group: &str,
) -> Result<Vec<u8>, String> {
    if models.is_empty() || models.iter().any(|m| !text_model(m)) {
        return Err("分组没有可导入的完整文本模型目录".into());
    }
    let mut root: Value = match original {
        Some(bytes) => serde_json::from_slice(bytes).map_err(|_| "WorkBuddy 模型配置格式有误")?,
        None => json!([]),
    };
    let entries = if root.is_array() {
        root.as_array_mut()
    } else {
        root.get_mut("models").and_then(Value::as_array_mut)
    }
    .ok_or("WorkBuddy 模型配置格式不受支持")?;
    let removed: Vec<_> = entries
        .iter()
        .filter(|e| e["soloapiConnectManaged"] == true)
        .filter_map(|e| e["id"].as_str().map(str::to_string))
        .collect();
    entries.retain(|e| e["soloapiConnectManaged"] != true);
    if let Some(available) = root
        .get_mut("availableModels")
        .and_then(Value::as_array_mut)
    {
        available.retain(|v| v.as_str().is_none_or(|id| !removed.iter().any(|m| m == id)));
    }
    let mut bytes = serde_json::to_vec(&root).map_err(|_| "WorkBuddy 配置生成失败")?;
    for model in models {
        bytes = workbuddy(Some(&bytes), model, key, group)?;
    }
    let mut root: Value = serde_json::from_slice(&bytes).map_err(|_| "WorkBuddy 配置生成失败")?;
    let entries = if root.is_array() {
        root.as_array_mut()
    } else {
        root.get_mut("models").and_then(Value::as_array_mut)
    }
    .ok_or("WorkBuddy 配置生成失败")?;
    for entry in entries {
        if entry["id"]
            .as_str()
            .is_some_and(|id| models.iter().any(|m| m == id))
        {
            entry["soloapiConnectManaged"] = json!(true);
        }
    }
    serde_json::to_vec_pretty(&root).map_err(|_| "WorkBuddy 配置生成失败".into())
}

fn yaml_has_explicit_tag(text: &str) -> bool {
    for line in text.lines() {
        let mut single = false;
        let mut double = false;
        let mut escape = false;
        let mut previous = ' ';
        for ch in line.chars() {
            if double && escape {
                escape = false;
                previous = ch;
                continue;
            }
            if double && ch == '\\' {
                escape = true;
                previous = ch;
                continue;
            }
            if ch == '\'' && !double {
                single = !single;
                previous = ch;
                continue;
            }
            if ch == '"' && !single {
                double = !double;
                previous = ch;
                continue;
            }
            if !single && !double {
                if ch == '#' && previous.is_whitespace() {
                    break;
                }
                if ch == '!' && (previous.is_whitespace() || "[{,:".contains(previous)) {
                    return true;
                }
            }
            previous = ch;
        }
    }
    false
}

fn parse_yaml(bytes: Option<&[u8]>, empty: Yaml) -> Result<Yaml, String> {
    // serde_yaml can discard tags in the core (!!) namespace. Refuse explicit
    // tag syntax before parsing so a Cordis !!js expression cannot become text.
    if bytes.is_some_and(|b| std::str::from_utf8(b).is_ok_and(yaml_has_explicit_tag)) {
        return Err("DSH 配置包含 YAML 标签或动态表达式，助手不会自动改写".into());
    }
    let value = match bytes {
        Some(bytes) => serde_yaml::from_slice(bytes)
            .map_err(|_| "DSH YAML 格式有误，已停止写入（错误原文可能含密钥，未输出）")?,
        None => empty,
    };
    fn dynamic(value: &Yaml) -> bool {
        match value {
            Yaml::Tagged(_) => true,
            Yaml::Sequence(items) => items.iter().any(dynamic),
            Yaml::Mapping(map) => map
                .iter()
                .any(|(key, value)| dynamic(key) || dynamic(value)),
            _ => false,
        }
    }
    if dynamic(&value) {
        return Err(
            "DSH 配置包含动态 YAML 表达式，助手不能安全改写；请联系支持处理，原文件未改动".into(),
        );
    }
    Ok(value)
}

fn object(value: &mut Yaml) -> Result<&mut Mapping, String> {
    value
        .as_mapping_mut()
        .ok_or_else(|| "DSH 配置字段不是预期的对象，已停止写入".into())
}

fn child<'a>(map: &'a mut Mapping, name: &str) -> Result<&'a mut Mapping, String> {
    object(
        map.entry(Yaml::String(name.into()))
            .or_insert_with(|| Yaml::Mapping(Mapping::new())),
    )
}

#[cfg(test)]
pub(super) fn dsh(
    patch_bytes: Option<&[u8]>,
    credential_bytes: Option<&[u8]>,
    model: &str,
    key: &str,
    source_app: &str,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    dsh_models(
        patch_bytes,
        credential_bytes,
        &[model.into()],
        model,
        key,
        source_app,
    )
}

pub(super) fn dsh_models(
    patch_bytes: Option<&[u8]>,
    credential_bytes: Option<&[u8]>,
    models: &[String],
    model: &str,
    key: &str,
    source_app: &str,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    if models.is_empty()
        || !models.iter().any(|m| m == model)
        || models.iter().any(|m| !text_model(m))
    {
        return Err("DSH 模型目录无效或未包含所选模型，原配置未修改".into());
    }
    // Gemini uses a distinct gateway protocol. Split a mixed inventory into
    // two providers, with the selected model's protocol retaining the legacy
    // provider ID. Both providers share the same authorized group credential.
    let gemini = source_app == "gemini" || model.starts_with("gemini-");
    let compatible: Vec<_> = models
        .iter()
        .filter(|m| (source_app == "gemini" || m.starts_with("gemini-")) == gemini)
        .map(|m| json!({"id":m}))
        .collect();
    let mut patch = parse_yaml(patch_bytes, Yaml::Sequence(vec![]))?;
    if patch.is_null() {
        patch = Yaml::Sequence(vec![]);
    }
    let entries = patch
        .as_sequence_mut()
        .ok_or("DSH profile patch 必须是列表，已停止写入")?;
    let indices: Vec<_> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, v)| (v.get("id").and_then(Yaml::as_str) == Some("llm-pi-ai")).then_some(i))
        .collect();
    if indices.len() > 1 {
        return Err("DSH 存在多处 llm-pi-ai 覆盖，无法确认配置优先级".into());
    }
    let index = if let Some(index) = indices.first() {
        *index
    } else {
        entries.push(
            serde_yaml::to_value(json!({"id":"llm-pi-ai","config":{}}))
                .map_err(|_| "配置生成失败")?,
        );
        entries.len() - 1
    };
    let entry = object(&mut entries[index])?;
    if entry.get("disabled").and_then(Yaml::as_bool) == Some(true)
        || entry.contains_key("remove")
        || entry.contains_key("insert")
    {
        return Err("DSH 的模型插件被停用或使用特殊覆盖，助手不会改变该策略".into());
    }
    let providers = child(child(entry, "config")?, "providers")?;
    if let Some(existing) = providers.get(DSH_AUX_PROVIDER) {
        if existing
            .get("baseURL")
            .and_then(Yaml::as_str)
            .is_none_or(|url| super::validate_origin(url).is_err())
            || existing.get("apiKeyEnv").and_then(Yaml::as_str) != Some(DSH_KEY)
        {
            return Err("DSH 已有同名模型供应商不属于助手，原配置未修改".into());
        }
    }
    if let Some(existing) = providers.get(DSH_PROVIDER) {
        if existing
            .get("baseURL")
            .and_then(Yaml::as_str)
            .is_none_or(|url| super::validate_origin(url).is_err())
            || existing.get("apiKeyEnv").and_then(Yaml::as_str) != Some(DSH_KEY)
        {
            return Err("DSH 已有同名供应商不是助手管理的 SoloAPI 配置，未覆盖".into());
        }
    }
    let original_source = source_app;
    let source_app = if model.starts_with("gemini-") {
        "gemini"
    } else {
        source_app
    };
    let (api, base) = match source_app {
        "claude" => ("anthropic-messages", "https://api.soloapi.cc"),
        // Gemini currently has a Chat bridge, but no proven Responses bridge.
        "gemini" => ("openai-completions", "https://api.soloapi.cc/v1"),
        _ => ("openai-responses", "https://api.soloapi.cc/v1"),
    };
    let mut managed = providers
        .get(DSH_PROVIDER)
        .cloned()
        .unwrap_or_else(|| Yaml::Mapping(Mapping::new()));
    let managed_map = object(&mut managed)?;
    let generated = serde_yaml::to_value(
        json!({"api":api,"baseURL":base,"apiKeyEnv":DSH_KEY,"models":compatible}),
    )
    .map_err(|_| "DSH 模型配置生成失败")?;
    for (key, value) in generated.as_mapping().expect("generated mapping") {
        managed_map.insert(key.clone(), value.clone());
    }
    providers.insert(Yaml::String(DSH_PROVIDER.into()), managed);
    let other: Vec<_> = models
        .iter()
        .filter(|m| (original_source == "gemini" || m.starts_with("gemini-")) != gemini)
        .map(|m| json!({"id":m}))
        .collect();
    if other.is_empty() {
        providers.remove(DSH_AUX_PROVIDER);
    } else {
        let other_api = if !gemini {
            "openai-completions"
        } else if original_source == "claude" {
            "anthropic-messages"
        } else {
            "openai-responses"
        };
        let other_base = if other_api == "anthropic-messages" {
            "https://api.soloapi.cc"
        } else {
            "https://api.soloapi.cc/v1"
        };
        let generated = serde_yaml::to_value(json!({
            "api":other_api,"baseURL":other_base,"apiKeyEnv":DSH_KEY,"models":other
        }))
        .map_err(|_| "DSH 模型配置生成失败")?;
        let mut auxiliary = providers
            .get(DSH_AUX_PROVIDER)
            .cloned()
            .unwrap_or_else(|| Yaml::Mapping(Mapping::new()));
        for (key, value) in generated.as_mapping().expect("generated mapping") {
            object(&mut auxiliary)?.insert(key.clone(), value.clone());
        }
        providers.insert(Yaml::String(DSH_AUX_PROVIDER.into()), auxiliary);
    }
    // The official desktop model picker persists this same live default.
    // Only new sessions follow it; existing conversations retain their model.
    let defaults: Vec<_> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, v)| {
            (v.get("id").and_then(Yaml::as_str) == Some("agent-default-model")).then_some(i)
        })
        .collect();
    if defaults.len() > 1 {
        return Err("DSH 默认模型存在多处覆盖，已停止写入".into());
    }
    let index = if let Some(i) = defaults.first() {
        *i
    } else {
        entries.push(
            serde_yaml::to_value(json!({"id":"agent-default-model","config":{}}))
                .map_err(|_| "配置生成失败")?,
        );
        entries.len() - 1
    };
    let default_entry = object(&mut entries[index])?;
    if default_entry.get("disabled").and_then(Yaml::as_bool) == Some(true) {
        return Err("DSH 默认模型插件已停用，助手不会更改该策略".into());
    }
    let selection = child(default_entry, "config")?;
    selection.insert(
        Yaml::String("provider".into()),
        Yaml::String(DSH_PROVIDER.into()),
    );
    selection.insert(Yaml::String("model".into()), Yaml::String(model.into()));
    selection.remove("reasoningEffort");
    let mut credentials = parse_yaml(
        credential_bytes,
        serde_yaml::to_value(json!({"version":1})).map_err(|_| "配置生成失败")?,
    )?;
    let store = object(&mut credentials)?;
    if store.get("version").and_then(Yaml::as_u64) != Some(1) {
        return Err("DSH 凭据版本不受支持，请先用官方桌面版完成初始化".into());
    }
    child(store, "refs")?.insert(Yaml::String(DSH_KEY.into()), Yaml::String(key.into()));
    let encode = |v: &Yaml| {
        serde_yaml::to_string(v)
            .map(String::into_bytes)
            .map_err(|_| "DSH 配置生成失败".to_string())
    };
    Ok((encode(&patch)?, encode(&credentials)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dsh_restore_does_not_roll_back_web_credentials() {
        let old = b"# original\nversion: 1\nrefs:\n  OTHER: old\n";
        let now=b"version: 1\nrefs:\n  OTHER: rotated\n  SOLOAPI_CONNECT_DSH_KEY: ours\nrecords:\n  web-login:\n    payload: refreshed\n";
        let restored = restore_dsh_credentials(Some(old), Some(now))
            .unwrap()
            .unwrap();
        let restored: Yaml = serde_yaml::from_slice(&restored).unwrap();
        assert_eq!(restored["refs"]["OTHER"].as_str(), Some("rotated"));
        assert!(restored["refs"].get(DSH_KEY).is_none());
        assert_eq!(
            restored["records"]["web-login"]["payload"].as_str(),
            Some("refreshed")
        );
        let unchanged = b"version: 1\nrefs:\n  OTHER: old\n  SOLOAPI_CONNECT_DSH_KEY: ours\n";
        assert_eq!(
            restore_dsh_credentials(Some(old), Some(unchanged)).unwrap(),
            Some(old.to_vec())
        );
    }
    #[test]
    #[ignore = "Explicit local desktop integration fixture export; does not call a model"]
    fn export_desktop_integration_fixtures() {
        let root = std::path::PathBuf::from(
            std::env::var("SOLOAPI_DESKTOP_FIXTURE_DIR").expect("explicit fixture directory"),
        );
        assert!(root.is_absolute() && root.is_dir());
        let load = |name: &str| std::fs::read(root.join(name)).ok();
        let wb = load("workbuddy-before.json");
        let patch = load("dsh-before.yml");
        let creds = load("dsh-credentials-before.yaml");
        let work = workbuddy(
            wb.as_deref(),
            "gpt-6-astra",
            "soloapi-test-not-a-real-key",
            "本机集成测试",
        )
        .unwrap();
        let (dsh_patch, dsh_creds) = dsh(
            patch.as_deref(),
            creds.as_deref(),
            "claude-sonnet-4-6",
            "soloapi-test-not-a-real-key",
            "claude",
        )
        .unwrap();
        assert!(serde_json::from_slice::<Value>(&work).is_ok());
        let value: Yaml = serde_yaml::from_slice(&dsh_patch).unwrap();
        assert!(value
            .as_sequence()
            .unwrap()
            .iter()
            .any(|v| v["id"].as_str() == Some("agent-default-model")
                && v["config"]["provider"].as_str() == Some(DSH_PROVIDER)));
        std::fs::write(root.join("workbuddy-after.json"), work).unwrap();
        std::fs::write(root.join("dsh-after.yml"), dsh_patch).unwrap();
        std::fs::write(root.join("dsh-credentials-after.yaml"), dsh_creds).unwrap();
    }
    #[test]
    fn workbuddy_preserves_other_models_and_rejects_collisions() {
        let input=br#"{"models":[{"id":"other","apiKey":"untouched","url":"https://other.test"}],"availableModels":["other"],"unknown":42}"#;
        let out = workbuddy(Some(input), "gpt-model", "new-key", "Group").unwrap();
        let v: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(v["models"][0]["apiKey"], "untouched");
        assert_eq!(v["unknown"], 42);
        assert_eq!(v["availableModels"], json!(["other", "gpt-model"]));
        assert!(workbuddy(Some(input), "other", "new-key", "Group").is_err());
        let again = workbuddy(Some(&out), "gpt-model", "rotated", "Next").unwrap();
        let again: Value = serde_json::from_slice(&again).unwrap();
        assert_eq!(again["models"].as_array().unwrap().len(), 2);
        assert_eq!(again["models"][1]["apiKey"], "rotated");
    }
    #[test]
    fn workbuddy_accepts_its_actual_array_format() {
        let out = workbuddy(Some(b"[]"), "claude-model", "key", "Claude").unwrap();
        let v: Value = serde_json::from_slice(&out).unwrap();
        assert!(v.is_array());
        assert_eq!(v[0]["url"], "https://api.soloapi.cc/v1/chat/completions");
    }

    #[test]
    fn soloapi_workbuddy_bulk_switch_replaces_only_owned_models() {
        let original = br#"{"models":[{"id":"other","url":"https://other.test","apiKey":"keep"}],"availableModels":["other"],"keep":true}"#;
        let first = workbuddy_models(
            Some(original),
            &[
                "gpt-one".into(),
                "claude-sonnet-4-6".into(),
                "deepseek-v4-pro".into(),
            ],
            "group-one",
            "First",
        )
        .unwrap();
        let v: Value = serde_json::from_slice(&first).unwrap();
        assert_eq!(v["models"].as_array().unwrap().len(), 4);
        assert_eq!(v["models"][0]["apiKey"], "keep");
        assert!(v["models"]
            .as_array()
            .unwrap()
            .iter()
            .skip(1)
            .all(|m| m["apiKey"] == "group-one"));
        let second =
            workbuddy_models(Some(&first), &["gpt-two".into()], "group-two", "Second").unwrap();
        let v: Value = serde_json::from_slice(&second).unwrap();
        assert_eq!(v["models"].as_array().unwrap().len(), 2);
        assert_eq!(v["availableModels"], json!(["other", "gpt-two"]));
        assert_eq!(v["keep"], true);
        assert!(workbuddy_models(Some(original), &["other".into()], "new", "Collision").is_err());
        assert!(workbuddy_models(None, &["gpt-image-2".into()], "new", "Images").is_err());
    }
    #[test]
    fn dsh_merges_providers_and_keeps_credentials_out_of_patch() {
        let patch=b"- id: llm-pi-ai\n  config:\n    providers:\n      other:\n        baseURL: https://other.test\n- id: unrelated\n  config:\n    keep: true\n";
        let store=b"version: 1\nrefs:\n  OTHER_KEY: keep-secret\nrecords:\n  browser-session:\n    keep: true\n";
        let (out, keys) = dsh(
            Some(patch),
            Some(store),
            "claude-model",
            "new-secret",
            "claude",
        )
        .unwrap();
        let p: Yaml = serde_yaml::from_slice(&out).unwrap();
        let k: Yaml = serde_yaml::from_slice(&keys).unwrap();
        assert_eq!(
            p[0]["config"]["providers"]["other"]["baseURL"].as_str(),
            Some("https://other.test")
        );
        assert_eq!(p[1]["config"]["keep"].as_bool(), Some(true));
        assert_eq!(
            p[0]["config"]["providers"][DSH_PROVIDER]["api"].as_str(),
            Some("anthropic-messages")
        );
        assert!(!String::from_utf8(out).unwrap().contains("new-secret"));
        assert_eq!(k["refs"]["OTHER_KEY"].as_str(), Some("keep-secret"));
        assert_eq!(
            k["records"]["browser-session"]["keep"].as_bool(),
            Some(true)
        );
        assert_eq!(k["refs"][DSH_KEY].as_str(), Some("new-secret"));
    }
    #[test]
    fn dsh_does_not_guess_dynamic_or_ambiguous_configs() {
        assert!(dsh(
            Some(b"# default header: (!!js expressions allowed)\n[]\n"),
            None,
            "m",
            "k",
            "codex"
        )
        .is_ok());
        assert!(!yaml_has_explicit_tag(
            "name: 'literal !!js text' # !!js in a comment\n"
        ));
        assert!(dsh(
            Some(b"- id: llm-pi-ai\n- id: llm-pi-ai\n"),
            None,
            "m",
            "k",
            "codex"
        )
        .is_err());
        assert!(dsh(
            Some(b"- id: other\n  config: !!js expression\n"),
            None,
            "m",
            "k",
            "codex"
        )
        .is_err());
        assert!(dsh(Some(b"[]"), Some(b"version: 2\n"), "m", "k", "codex").is_err());
        let (out, _) = dsh(None, None, "gemini-model", "k", "gemini").unwrap();
        assert!(String::from_utf8(out)
            .unwrap()
            .contains("openai-completions"));
    }
}
