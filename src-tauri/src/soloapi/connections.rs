//! Persist successful connections and inspect their effective fields without rewriting them.
use crate::{provider::Provider, store::AppState};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tauri::Manager;

const SETTING: &str = "soloapi_connections_v1";

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Launch {
    pub executable: PathBuf,
    pub directory: PathBuf,
    pub executable_hash: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct Record {
    id: String,
    app: String,
    account: String,
    group: String,
    model: String,
    models: Vec<String>,
    files: Vec<PathBuf>,
    expected: String,
    launch: Option<Launch>,
    configured_at: i64,
    #[serde(default)]
    catalog_revision: u8,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionStatus {
    id: String,
    app: String,
    account: String,
    group: String,
    model: String,
    model_count: usize,
    status: String,
    message: String,
    running: Option<bool>,
    configured_at: i64,
    checked_at: i64,
}

fn records(state: &AppState) -> Result<Vec<Record>, String> {
    let mut saved: Vec<Record> = state
        .db
        .get_setting(SETTING)
        .map_err(|e| e.to_string())?
        .map(|s| {
            serde_json::from_str(&s)
                .map_err(|_| "接入记录无法读取；现有客户端配置未改动".to_string())
        })
        .unwrap_or_else(|| Ok(vec![]))?;
    // Existing native integrations can be recognized without a new write/key.
    // A saved provider alone is insufficient: compare the actual connection fields.
    for app in [
        crate::app_config::AppType::Codex,
        crate::app_config::AppType::Claude,
        crate::app_config::AppType::ClaudeDesktop,
    ] {
        let Ok(files) = super::paths::current_files(&app) else {
            continue;
        };
        if saved
            .iter()
            .any(|r| r.app == app.as_str() && r.files == files)
        {
            continue;
        }
        let Some(provider) = crate::settings::get_effective_current_provider(&state.db, &app)
            .ok()
            .flatten()
            .and_then(|id| {
                state
                    .db
                    .get_provider_by_id(&id, app.as_str())
                    .ok()
                    .flatten()
            })
            .filter(|p| {
                p.website_url.as_deref() == Some(super::catalog::SITE)
                    && crate::relay::is_managed(&p.id)
            })
        else {
            continue;
        };
        let model = crate::relay::provider_config::selected_model(&app, &provider.settings_config)
            .unwrap_or_default();
        let mut r = Record {
            id: format!("legacy-{}", app.as_str()),
            app: app.as_str().into(),
            account: String::new(),
            group: provider.name.clone(),
            model: model.clone(),
            models: vec![model],
            files,
            expected: String::new(),
            launch: None,
            configured_at: 0,
            catalog_revision: 0,
        };
        let matched = legacy_matches(&app, &provider, &r.files).unwrap_or(false);
        if matched {
            r.expected = fingerprint(&r).unwrap_or_default();
        }
        saved.push(r);
    }
    Ok(saved)
}

fn legacy_matches(
    app: &crate::app_config::AppType,
    provider: &Provider,
    files: &[PathBuf],
) -> Result<bool, String> {
    let expected_key =
        crate::relay::provider_config::extract_api_key(&provider.settings_config, app)
            .ok_or("没有已保存的 Key")?;
    if matches!(app, crate::app_config::AppType::ClaudeDesktop) {
        let values = files
            .iter()
            .map(|p| read(p).and_then(|v| parse_json(v.as_deref())))
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(values[0]["deploymentMode"] == "3p"
            && values[1]["deploymentMode"] == "3p"
            && values[3]["appliedId"] == crate::claude_desktop_config::PROFILE_ID
            && values[2]["inferenceGatewayBaseUrl"]
                .as_str()
                .is_some_and(|u| super::validate_origin(u).is_ok())
            && values[2]["inferenceGatewayApiKey"] == expected_key);
    }
    let live =
        crate::services::provider::read_live_settings(app.clone()).map_err(|e| e.to_string())?;
    let actual_key = crate::relay::provider_config::extract_api_key(&live, app);
    let actual_model = crate::relay::provider_config::selected_model(app, &live);
    let actual = Provider::with_id("live".into(), String::new(), live, None);
    let adapter = crate::proxy::providers::get_adapter(app).ok_or("协议不受支持")?;
    let base = adapter
        .extract_base_url(&actual)
        .map_err(|e| e.to_string())?;
    let expected_base = adapter
        .extract_base_url(provider)
        .map_err(|e| e.to_string())?;
    Ok(super::validate_origin(&base).is_ok()
        && base.trim_end_matches('/') == expected_base.trim_end_matches('/')
        && actual_key.as_deref() == Some(&expected_key)
        && actual_model
            == crate::relay::provider_config::selected_model(app, &provider.settings_config))
}

fn save(state: &AppState, records: &[Record]) -> Result<(), String> {
    state
        .db
        .set_setting(
            SETTING,
            &serde_json::to_string(records).map_err(|_| "接入记录保存失败")?,
        )
        .map_err(|e| e.to_string())
}

pub(super) fn file_hash(path: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|_| "无法核对软件安装文件")?;
    let mut hash = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf).map_err(|_| "无法核对软件安装文件")?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(hex::encode(hash.finalize()))
}

fn read(path: &Path) -> Result<Option<Vec<u8>>, String> {
    if super::paths::canonical_path(path)? != path
        || std::fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink())
    {
        return Err("配置位置已改变，请重新识别".into());
    }
    match std::fs::metadata(path) {
        Ok(m) if !m.is_file() || m.len() > 32 * 1024 * 1024 => {
            return Err("配置文件类型或大小异常".into())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("暂时无法读取配置文件".into()),
        _ => {}
    }
    std::fs::read(path)
        .map(Some)
        .map_err(|_| "暂时无法读取配置文件".into())
}

fn parse_json(bytes: Option<&[u8]>) -> Result<Value, String> {
    bytes
        .map(|b| serde_json::from_slice(b).map_err(|_| "配置格式暂时无法读取".into()))
        .unwrap_or_else(|| Ok(Value::Null))
}

/// A semantic projection excludes app housekeeping fields, file formatting and
/// unrelated providers. Secret values are hashed and never returned to the UI.
fn projection(app: &str, files: &[Option<Vec<u8>>], models: &[String]) -> Result<Value, String> {
    let bytes = |i: usize| files.get(i).and_then(|v| v.as_deref());
    match app {
        "codex" => {
            let config: toml::Value = toml::from_str(
                std::str::from_utf8(bytes(0).ok_or("配置文件不存在")?)
                    .map_err(|_| "配置编码无法读取")?,
            )
            .map_err(|_| "配置格式无法读取")?;
            let name = config
                .get("model_provider")
                .and_then(toml::Value::as_str)
                .ok_or("未启用 SoloAPI 供应商")?;
            let p = config
                .get("model_providers")
                .and_then(|p| p.get(name))
                .ok_or("供应商配置不存在")?;
            Ok(
                json!({"model":config.get("model"),"provider":name,"connection":p,"auth":parse_json(bytes(1))?,
                    "catalogPointer":config.get("model_catalog_json"),"catalog":parse_json(bytes(2))?}),
            )
        }
        "claude" => {
            let config = parse_json(bytes(0))?;
            let env = config["env"].as_object().ok_or("模型配置不存在")?;
            let relevant: serde_json::Map<String, Value> = env
                .iter()
                .filter(|(k, _)| {
                    k.starts_with("ANTHROPIC_")
                        || k.as_str() == "CLAUDE_CODE_SUBAGENT_MODEL"
                        || k.as_str() == "CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY"
                })
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            Ok(
                json!({"env": relevant, "model":config["model"],"modelPicker":config["modelPicker"],"availableModels":config["availableModels"]}),
            )
        }
        "claude-desktop" => {
            let normal = parse_json(bytes(0))?;
            let threep = parse_json(bytes(1))?;
            let profile = parse_json(bytes(2))?;
            let meta = parse_json(bytes(3))?;
            Ok(
                json!({"normalMode":normal["deploymentMode"], "mode":threep["deploymentMode"],
                "enterprise":threep["enterpriseConfig"], "applied":meta["appliedId"], "profile":profile}),
            )
        }
        "workbuddy" => {
            let config = parse_json(bytes(0))?;
            let entries = config
                .as_array()
                .or_else(|| config["models"].as_array())
                .ok_or("模型列表无法读取")?;
            let mut selected = Vec::new();
            for model in models {
                let found: Vec<_> = entries
                    .iter()
                    .filter(|e| e["id"].as_str() == Some(model))
                    .collect();
                if found.len() != 1 {
                    return Err("已导入的模型被移除或出现重复，请检查 WorkBuddy 配置".into());
                }
                let e = found[0];
                // WorkBuddy may protect apiKey after loading. Keep a credential
                // presence check; this status certifies imported entries, not a paid call.
                selected.push(json!({"id":e["id"],"name":e["name"],"vendor":e["vendor"],"url":e["url"],
                    "disabled":e["disabled"],"custom":e["useCustomProtocol"],"tools":e["supportsToolCall"],
                    "hasKey":e.get("apiKey").is_some_and(|v| !v.is_null() && v.as_str() != Some(""))}));
            }
            Ok(json!(selected))
        }
        "dsh" => {
            let patch: serde_yaml::Value =
                serde_yaml::from_slice(bytes(0).ok_or("DSH 配置不存在")?)
                    .map_err(|_| "DSH 配置无法读取")?;
            let keys: serde_yaml::Value = serde_yaml::from_slice(bytes(1).ok_or("DSH 凭据不存在")?)
                .map_err(|_| "DSH 凭据无法读取")?;
            let entries = patch.as_sequence().ok_or("DSH 配置结构不受支持")?;
            let relevant: Vec<_> = entries.iter().filter(|e| matches!(e["id"].as_str(), Some("llm-pi-ai" | "agent-default-model")))
                .map(|e| {
                    if e["id"].as_str() == Some("llm-pi-ai") {
                        json!({"id":"llm-pi-ai", "disabled":e["disabled"],"remove":e["remove"],
                            "provider":e["config"]["providers"][super::desktop_formats::DSH_PROVIDER],
                            "otherProtocol":e["config"]["providers"][super::desktop_formats::DSH_AUX_PROVIDER]})
                    } else { serde_json::to_value(e).unwrap_or(Value::Null) }
                }).collect();
            Ok(json!({"entries":relevant,"key":keys["refs"][super::desktop_formats::DSH_KEY]}))
        }
        _ => Err("不支持此软件".into()),
    }
}

fn fingerprint(record: &Record) -> Result<String, String> {
    let data = record
        .files
        .iter()
        .map(|p| read(p))
        .collect::<Result<Vec<_>, _>>()?;
    if record.configured_at > 0 {
        super::model_sync::verify(&record.app, &data, &record.models, &record.model)?;
    }
    let projection = projection(&record.app, &data, &record.models)?;
    Ok(hex::encode(Sha256::digest(
        serde_json::to_vec(&projection).map_err(|_| "配置状态无法读取")?,
    )))
}

pub(super) fn record(
    state: &AppState,
    app: &str,
    provider: &Provider,
    model: &str,
    files: Vec<PathBuf>,
    launch: Option<Launch>,
) -> Result<String, String> {
    let account_id = provider.meta.as_ref().and_then(|m| m.loongport_account_id);
    let account = {
        let vault = state.db.secrets.read().map_err(|e| e.to_string())?;
        let conn = state.db.conn.lock().map_err(|_| "账户状态不可用")?;
        crate::relay::creds::list(&conn, &vault)
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|a| super::catalog::official_site(&a.site_origin) && a.account_id == account_id)
            .map(|a| a.account_label)
            .unwrap_or_default()
    };
    let mut record = Record {
        id: hex::encode(Sha256::digest(format!("{app}:{files:?}").as_bytes())),
        app: app.into(),
        account,
        group: provider.name.clone(),
        model: model.into(),
        models: super::model_sync::inventory(app, provider)?,
        files,
        expected: String::new(),
        launch,
        configured_at: chrono::Utc::now().timestamp(),
        catalog_revision: 1,
    };
    if super::desktop::Kind::parse(app).is_none() {
        let kind = super::paths::kind(app)?;
        if !legacy_matches(&kind, provider, &record.files)? {
            return Err("回读的地址、密钥或模型与所选配置不一致，未标记为已启用".into());
        }
        if app == "claude-desktop" {
            let profile = parse_json(read(&record.files[2])?.as_deref())?;
            let found = profile["inferenceModels"].as_array().is_some_and(|models| {
                models
                    .iter()
                    .any(|m| m.as_str().or_else(|| m["name"].as_str()) == Some(model))
            });
            if !found {
                return Err("Claude Desktop 未加载所选模型，未标记为已启用".into());
            }
        }
    }
    record.expected = fingerprint(&record)?;
    let id = record.id.clone();
    let mut saved = records(state)?;
    saved.retain(|r| r.app != record.app || r.files != record.files);
    saved.push(record);
    save(state, &saved)?;
    Ok(id)
}

pub(super) fn forget(state: &AppState, app: &str, files: &[PathBuf]) -> Result<(), String> {
    let mut saved = records(state)?;
    saved.retain(|r| r.app != app || r.files != files);
    save(state, &saved)
}

fn inspect(record: &Record) -> (String, String) {
    if super::desktop::Kind::parse(&record.app).is_none() {
        match super::paths::kind(&record.app).and_then(|a| super::paths::current_files(&a)) {
            Ok(files) if files != record.files => {
                return ("changed".into(), "软件当前使用的配置位置已改变".into())
            }
            Err(e) => return ("unknown".into(), e),
            _ => {}
        }
    }
    if record.catalog_revision == 0 {
        return ("needsModelSync".into(), "检测到旧版接入记录。原配置已保留，请同步一次完整模型列表后再核验；不会自动重写文件或创建密钥。".into());
    }
    match fingerprint(record) {
        Ok(hash) if hash == record.expected => {
            if record.app == "workbuddy" {
                (
                    "modelsAdded".into(),
                    "模型已添加，打开 WorkBuddy 后选择所需模型即可；无需再次配置。".into(),
                )
            } else {
                (
                    "enabled".into(),
                    "配置已启用，直接打开软件并新建对话即可；无需再次配置。".into(),
                )
            }
        }
        Ok(_) => (
            "changed".into(),
            "配置已在软件或其他工具中改变，保留现有内容；需要时再更换配置。".into(),
        ),
        Err(e) => ("unknown".into(), e),
    }
}

#[tauri::command]
pub async fn soloapi_connections(
    app_handle: tauri::AppHandle,
) -> Result<Vec<ConnectionStatus>, String> {
    let saved = records(&app_handle.state::<AppState>())?;
    let mut output = Vec::new();
    for record in saved {
        let (mut status, mut message) = inspect(&record);
        let running = if let Some(kind) = super::desktop::Kind::parse(&record.app) {
            match super::desktop::connection_runtime(kind, &record.files) {
                Ok(running) => Some(running),
                Err(e) => {
                    status = "unknown".into();
                    message = e;
                    None
                }
            }
        } else {
            let running = super::soloapi_preflight(record.app.clone())
                .await
                .ok()
                .map(|p| p.running);
            if running == Some(true) {
                let actual =
                    super::paths::kind(&record.app).and_then(|app| super::paths::discover(&app));
                let matches = actual.is_ok_and(|found| {
                    found.choices.iter().any(|choice| {
                        choice.automatic
                            && choice
                                .files
                                .iter()
                                .map(|f| super::paths::canonical_path(Path::new(&f.path)))
                                .collect::<Result<Vec<_>, _>>()
                                .is_ok_and(|files| files == record.files)
                    })
                });
                if !matches {
                    status = "unknown".into();
                    message = "暂时无法核实正在运行的软件使用此配置；保存的配置仍保留".into();
                }
            }
            running
        };
        output.push(ConnectionStatus {
            id: record.id,
            app: record.app,
            account: record.account,
            group: record.group,
            model: record.model,
            model_count: record.models.len(),
            status,
            message,
            running,
            configured_at: record.configured_at,
            checked_at: chrono::Utc::now().timestamp(),
        });
    }
    Ok(output)
}

#[tauri::command]
pub async fn soloapi_open_connection(
    app_handle: tauri::AppHandle,
    id: String,
) -> Result<(), String> {
    let record = records(&app_handle.state::<AppState>())?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or("接入记录不存在，请刷新首页")?;
    if let Some(launch) = &record.launch {
        if file_hash(&launch.executable)? != launch.executable_hash {
            return Err(
                "软件安装版本已变化，请从原快捷方式打开并重新扫描位置；配置无需重写".into(),
            );
        }
        let kind = super::desktop::Kind::parse(&record.app).ok_or("软件类型不受支持")?;
        super::desktop::open_saved(kind, &launch.executable, &launch.directory, &record.files)
    } else {
        let kind = super::paths::kind(&record.app)?;
        if super::paths::current_files(&kind)? != record.files {
            return Err("软件当前配置位置已变化，请从原快捷方式打开或重新识别位置".into());
        }
        super::soloapi_open_client_for_detection(record.app).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn soloapi_status_ignores_housekeeping_but_detects_model_key_and_endpoint_changes() {
        let project =
            |v: Value| projection("claude", &[Some(serde_json::to_vec(&v).unwrap())], &[]).unwrap();
        let base = json!({"env":{"ANTHROPIC_MODEL":"one","ANTHROPIC_AUTH_TOKEN":"test","ANTHROPIC_BASE_URL":"https://api.soloapi.cc"}});
        let mut updated = base.clone();
        updated["lastWindow"] = json!(42);
        assert_eq!(project(base.clone()), project(updated));
        for field in [
            "ANTHROPIC_MODEL",
            "ANTHROPIC_AUTH_TOKEN",
            "ANTHROPIC_BASE_URL",
        ] {
            let mut updated = base.clone();
            updated["env"][field] = json!("changed");
            assert_ne!(project(base.clone()), project(updated));
        }
    }
    #[test]
    fn soloapi_workbuddy_status_tracks_all_imported_models_without_claiming_default_selection() {
        let bytes = super::super::desktop_formats::workbuddy_models(
            None,
            &["a".into(), "b".into()],
            "test",
            "Group",
        )
        .unwrap();
        let mut value: Value = serde_json::from_slice(&bytes).unwrap();
        let expected = projection("workbuddy", &[Some(bytes)], &["a".into(), "b".into()]).unwrap();
        value[0]["apiKey"] = json!("protected-by-workbuddy");
        assert_eq!(
            expected,
            projection(
                "workbuddy",
                &[Some(serde_json::to_vec(&value).unwrap())],
                &["a".into(), "b".into()]
            )
            .unwrap()
        );
        value.as_array_mut().unwrap().pop();
        assert!(projection(
            "workbuddy",
            &[Some(serde_json::to_vec(&value).unwrap())],
            &["a".into(), "b".into()]
        )
        .is_err());
    }
}
