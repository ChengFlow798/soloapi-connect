//! Read-only account catalogs and explicit, single-group key preparation.
use super::online_catalog;
use crate::{
    app_config::AppType,
    error::AppError,
    provider::{LoongportGroupIdentity, Provider, ProviderMeta},
    relay::{creds, managed, model_selection, provider_config, sub2api},
    store::AppState,
};
use serde::Serialize;
use std::collections::BTreeMap;
use tauri::Manager;

pub(super) const SITE: &str = "https://api.soloapi.cc";
pub(crate) const WEBSITE: &str = "https://susuantoken.com";
pub(crate) fn official_site(site: &str) -> bool {
    matches!(site, SITE | WEBSITE)
}

// Both explicitly trusted web origins use the same production account database.
// Preserve the old provider namespace and API URL; never move or delete secrets.
pub(super) fn official_accounts(accounts: Vec<creds::RelayAccount>) -> Vec<creds::RelayAccount> {
    let now = chrono::Utc::now().timestamp();
    let score = |a: &creds::RelayAccount| {
        u8::from(a.can_refresh(now)) * 2 + u8::from(a.site_origin == WEBSITE)
    };
    let mut rows: Vec<creds::RelayAccount> = Vec::new();
    for account in accounts
        .into_iter()
        .filter(|a| official_site(&a.site_origin))
    {
        if let Some(index) = rows
            .iter()
            .position(|a| account.account_id.is_some() && a.account_id == account.account_id)
        {
            if score(&account) > score(&rows[index]) {
                rows[index] = account;
            }
        } else {
            rows.push(account);
        }
    }
    rows
}
static PREPARE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogGroup {
    pub id: i64,
    pub name: String,
    pub platform: String,
    pub rate_multiplier: f64,
    pub models: Vec<String>,
    pub targets: Vec<String>,
    pub model_categories: BTreeMap<String, String>,
    pub model_targets: BTreeMap<String, Vec<String>>,
    pub issues: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogAccount {
    pub id: i64,
    pub label: String,
    pub groups: Vec<CatalogGroup>,
    pub error: Option<String>,
    pub categories: Vec<online_catalog::Category>,
    pub revision: Option<String>,
    pub stale: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedGroup {
    pub provider_id: String,
    pub source_app: String,
    pub models: Vec<String>,
    pub model: String,
    pub key_created: bool,
    pub model_categories: BTreeMap<String, String>,
    pub categories: Vec<online_catalog::Category>,
}

fn online_row(
    account: &creds::RelayAccount,
    doc: &online_catalog::Catalog,
    stale: bool,
) -> CatalogAccount {
    let groups = doc
        .groups
        .iter()
        .filter(|g| g.rate_multiplier < 10.0)
        .map(|g| {
            let model_targets = g
                .models
                .iter()
                .map(|m| {
                    let accepted = m
                        .targets
                        .iter()
                        .filter(|t| {
                            targets(&g.platform).contains(t)
                                && !target_models(t, std::slice::from_ref(&m.id)).is_empty()
                        })
                        .cloned()
                        .collect::<Vec<_>>();
                    (m.id.clone(), accepted)
                })
                .collect::<BTreeMap<_, _>>();
            let models = g
                .models
                .iter()
                .filter(|m| !model_targets[&m.id].is_empty())
                .map(|m| m.id.clone())
                .collect();
            let targets = model_targets
                .values()
                .flatten()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            CatalogGroup {
                id: g.id,
                name: g.name.clone(),
                platform: g.platform.clone(),
                rate_multiplier: g.rate_multiplier,
                models,
                targets,
                model_categories: g.categories(),
                model_targets,
                issues: g.issues.clone(),
            }
        })
        .collect();
    CatalogAccount {
        id: account.id,
        label: account.account_label.clone(),
        groups,
        error: if stale {
            Some("在线目录暂时无法读取，显示上次数据供查看；请联网刷新后配置".into())
        } else if doc.groups.iter().any(|g| g.status == "unavailable") {
            Some("部分分组的模型目录暂时无法读取，请刷新；已有配置保留".into())
        } else {
            None
        },
        categories: doc.categories.clone(),
        revision: Some(doc.revision.clone()),
        stale,
    }
}

pub(super) fn client(account: &creds::RelayAccount) -> Result<sub2api::Client, AppError> {
    if !official_site(&account.site_origin) || account.account_id.is_none() {
        return Err(AppError::Config("请先登录速算通账号".into()));
    }
    sub2api::Client::new(
        &account.site_origin,
        &account.auth_token,
        account.account_id,
        account.user_agent.as_deref(),
        account.cf_clearance.as_deref(),
    )
}

fn targets(platform: &str) -> Vec<String> {
    let names: &[&str] = match platform {
        "openai" | "anthropic" | "composite" | "grok" | "deepseek" | "kimi" | "zhipu"
        | "minimax" => &["codex", "claude", "claude-desktop", "workbuddy", "dsh"],
        // No verified Gemini -> Responses bridge. Do not offer that combination.
        "gemini" => &["claude", "workbuddy", "dsh"],
        _ => &[],
    };
    names.iter().map(|s| s.to_string()).collect()
}

fn source_for(target: &str, platform: &str) -> Result<AppType, AppError> {
    if !targets(platform).iter().any(|t| t == target) {
        return Err(AppError::Config("该分组暂不支持此软件".into()));
    }
    match target {
        "codex" => Ok(AppType::Codex),
        "claude" => Ok(AppType::Claude),
        "claude-desktop" => Ok(AppType::ClaudeDesktop),
        "workbuddy" | "dsh" => Ok(match platform {
            "anthropic" => AppType::Claude,
            "gemini" => AppType::Gemini,
            "grok" => AppType::GrokBuild,
            _ => AppType::Codex,
        }),
        _ => Err(AppError::Config("不支持此软件".into())),
    }
}

fn group_targets(group: &sub2api::Group) -> Vec<String> {
    let mut result = targets(&group.platform);
    if matches!(group.platform.as_str(), "openai" | "composite")
        && group.allow_messages_dispatch != Some(true)
    {
        result.retain(|target| target != "claude" && target != "claude-desktop");
    }
    result
}

pub(super) fn target_models(target: &str, models: &[String]) -> Vec<String> {
    model_selection::normalize_model_names(models.to_vec())
        .into_iter()
        .filter(|m| super::desktop_formats::text_model(m))
        .filter(|m| {
            target != "claude-desktop" || crate::claude_desktop_config::is_claude_safe_model_id(m)
        })
        .collect()
}

fn cached_models(state: &AppState, account: &creds::RelayAccount, group_id: i64) -> Vec<String> {
    let id = managed::provider_id_for(SITE, account.account_id, group_id);
    [
        "codex",
        "claude",
        "claude-desktop",
        "gemini",
        "grokbuild",
        "codex-image",
    ]
    .into_iter()
    .filter_map(|app| {
        state
            .db
            .get_provider_by_id(&id, app)
            .ok()
            .flatten()
            .map(|p| (app, p))
    })
    .flat_map(|(app, p)| {
        if app == "codex-image" {
            crate::relay::provider_config::selected_model(&AppType::CodexImage, &p.settings_config)
                .into_iter()
                .collect()
        } else {
            p.available_models.unwrap_or_default()
        }
    })
    .collect::<std::collections::BTreeSet<_>>()
    .into_iter()
    .collect()
}

#[tauri::command]
pub async fn soloapi_catalog(app_handle: tauri::AppHandle) -> Result<Vec<CatalogAccount>, String> {
    let accounts = {
        let state = app_handle.state::<AppState>();
        let vault = state.db.secrets.read().map_err(|e| e.to_string())?;
        let conn = state.db.conn.lock().map_err(|_| "账户状态不可用")?;
        creds::soloapi_account(&conn, &vault).map_err(|e| e.to_string())?
    };
    let mut rows = Vec::new();
    for account in official_accounts(accounts) {
        let browser_fallback = crate::commands::browser_api_fallback(&app_handle);
        let result = crate::commands::relay_read_with_refresh_retry(&app_handle, account.id, |a| {
            let browser_fallback = browser_fallback.clone();
            async move {
                let c = client(&a)?.with_browser_fallback(browser_fallback);
                if let Some(doc) = c.connect_catalog(None).await? {
                    return Ok((
                        Some(doc),
                        vec![],
                        std::collections::HashMap::new(),
                        std::collections::HashMap::new(),
                    ));
                }
                let groups = c.list_groups().await?;
                let rates = c.user_group_rates().await.unwrap_or_default();
                let hints = c.group_model_hints().await.unwrap_or_default();
                Ok((None, groups, rates, hints))
            }
        })
        .await;
        ensure_current_account(&app_handle.state::<AppState>(), account.id)?;
        let mut row = CatalogAccount {
            id: account.id,
            label: account.account_label.clone(),
            groups: vec![],
            error: None,
            categories: vec![],
            revision: None,
            stale: false,
        };
        match result {
            Ok((Some(doc), _, _, _)) => {
                online_catalog::save(&app_handle.state::<AppState>(), &account, &doc)?;
                rows.push(online_row(&account, &doc, false));
                continue;
            }
            Ok((None, groups, rates, hints)) => {
                let state = app_handle.state::<AppState>();
                row.groups = groups
                    .into_iter()
                    .filter(|g| g.is_usable_ignoring_platform() && !targets(&g.platform).is_empty())
                    .filter_map(|g| {
                        let raw = hints
                            .get(&g.id)
                            .filter(|models| !models.is_empty())
                            .cloned()
                            .unwrap_or_else(|| cached_models(&state, &account, g.id));
                        let models = target_models("workbuddy", &raw);
                        if !raw.is_empty() && models.is_empty() {
                            return None;
                        }
                        let mut available_targets = group_targets(&g);
                        if !models.is_empty() && target_models("claude-desktop", &models).is_empty()
                        {
                            available_targets.retain(|t| t != "claude-desktop");
                        }
                        Some(CatalogGroup {
                            id: g.id,
                            name: g.name,
                            targets: available_targets,
                            models,
                            platform: g.platform,
                            rate_multiplier: rates.get(&g.id).copied().unwrap_or(g.rate_multiplier),
                            model_categories: BTreeMap::new(),
                            model_targets: BTreeMap::new(),
                            issues: vec![],
                        })
                    })
                    .collect();
            }
            Err(e) => {
                if let Some(doc) = online_catalog::cached(&app_handle.state::<AppState>(), &account)
                {
                    rows.push(online_row(&account, &doc, true));
                    continue;
                }
                row.error = Some(e.to_string());
            }
        }
        rows.push(row);
    }
    Ok(rows)
}

fn usable_owned_key(k: &sub2api::ApiKey, user: Option<i64>, group: i64) -> bool {
    k.user_id == user
        && k.group_id == Some(group)
        && k.status == "active"
        && !k.key.is_empty()
        && k.expires_at.is_none_or(|t| t > chrono::Utc::now())
}

#[tauri::command]
pub async fn soloapi_prepare_group(
    app_handle: tauri::AppHandle,
    relay_id: i64,
    group_id: i64,
    app: String,
) -> Result<PreparedGroup, String> {
    // Covers simultaneous windows/clicks; server Idempotency-Key also deduplicates retries.
    let _guard = PREPARE_LOCK.lock().await;
    ensure_current_account(&app_handle.state::<AppState>(), relay_id)?;
    let account = crate::commands::usable_relay(&app_handle, relay_id)
        .await
        .map_err(|e| e.to_string())?;
    let c = client(&account)
        .map_err(|e| e.to_string())?
        .with_browser_fallback(crate::commands::browser_api_fallback(&app_handle));
    let online_all = c.connect_catalog(None).await.map_err(|e| e.to_string())?;
    let online = if online_all.is_some() {
        c.connect_catalog(Some(group_id))
            .await
            .map_err(|e| e.to_string())?
    } else {
        None
    };
    let online_group = online
        .as_ref()
        .map(|doc| {
            doc.groups
                .iter()
                .find(|g| g.id == group_id)
                .ok_or("当前账号已无此分组权限，请刷新目录")
        })
        .transpose()?;
    if let Some(g) = online_group {
        if g.status != "ready" || g.for_target(&app).is_empty() {
            return Err("该分组当前没有此客户端已确认可用的模型，请刷新或选择其他分组".into());
        }
    }
    let (group, source, key, created, mut models) =
        prepare_remote(&c, account.account_id, group_id, &app).await?;
    if let Some(g) = online_group {
        if g.platform != group.platform {
            return Err("分组协议已变化，请重新读取目录".into());
        }
        let accepted = g.for_target(&app);
        models.retain(|id| accepted.contains(id));
        if models.is_empty() {
            return Err("实时模型列表与接入目录已变化，请刷新后重新选择".into());
        }
    }
    ensure_current_account(&app_handle.state::<AppState>(), relay_id)?;
    let mut prepared = persist_prepared(
        &app_handle.state::<AppState>(),
        &account,
        group,
        source,
        key,
        created,
        models,
    )?;
    if let Some(doc) = online.as_ref() {
        if let Some(g) = online_group {
            prepared.model_categories = g.categories();
            prepared.categories = doc.categories.clone();
            if let Some(id) = g
                .recommended
                .get(&app)
                .filter(|id| prepared.models.contains(id))
            {
                prepared.model = id.clone();
            }
        }
        if let Some(all) = online_all.as_ref() {
            online_catalog::save(&app_handle.state::<AppState>(), &account, all)?;
        }
    }
    Ok(prepared)
}

fn ensure_current_account(state: &AppState, id: i64) -> Result<(), String> {
    let vault = state.db.secrets.read().map_err(|e| e.to_string())?;
    let conn = state.db.conn.lock().map_err(|_| "账户状态不可用")?;
    if creds::soloapi_account(&conn, &vault)
        .map_err(|e| e.to_string())?
        .first()
        .is_some_and(|a| a.id == id)
    {
        Ok(())
    } else {
        Err("登录账号已更换或退出，请刷新后重新选择分组".into())
    }
}

pub(super) fn ensure_provider_account(state: &AppState, provider: &Provider) -> Result<(), String> {
    let vault = state.db.secrets.read().map_err(|e| e.to_string())?;
    let conn = state.db.conn.lock().map_err(|_| "账户状态不可用")?;
    let current = creds::soloapi_account(&conn, &vault).map_err(|e| e.to_string())?;
    let owner = provider.meta.as_ref().and_then(|m| m.loongport_account_id);
    if owner.is_some() && current.first().is_some_and(|a| a.account_id == owner) {
        Ok(())
    } else {
        Err("请登录对应账号并重新选择分组，旧账号的配置不能用于本次导入".into())
    }
}

async fn prepare_remote(
    c: &sub2api::Client,
    account_id: Option<i64>,
    group_id: i64,
    app: &str,
) -> Result<(sub2api::Group, AppType, String, bool, Vec<String>), String> {
    let group = c
        .list_groups()
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|g| g.id == group_id && g.is_usable_ignoring_platform())
        .ok_or("该分组已停用或当前账号没有权限，请刷新后重选")?;
    if !group_targets(&group).iter().any(|target| target == app) {
        return Err("该分组未开放此软件需要的协议，请选择支持 Claude 的分组；配置未修改".into());
    }
    let source = source_for(app, &group.platform).map_err(|e| e.to_string())?;
    let existing: Vec<_> = c
        .list_keys(&crate::relay::provision::key_name_for(
            account_id,
            &group.platform,
            group_id,
        ))
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|k| usable_owned_key(k, account_id, group_id))
        .collect();
    let (key, created, key_meta) =
        crate::relay::provision::claim_or_create_key(c, account_id, &group, &existing)
            .await
            .map_err(|e| e.to_string())?;
    if !usable_owned_key(&key_meta, account_id, group_id) {
        return Err("返回的 Key 不属于当前账号和分组，或已失效；配置未写入".into());
    }
    // Failure never revokes the key. A retry can reuse it without creating another.
    let remote_models = sub2api::list_models(c.site_origin(), &key)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("无法读取该分组模型目录，请稍后重试；已取得的 Key 会保留复用")?;
    let models = target_models(app, &remote_models);
    if models.is_empty() {
        return Err(if app == "claude-desktop" {
            "该分组没有当前 Claude Desktop 直连模式接受的 Claude 模型；可选 Claude Code、WorkBuddy 或 DSH".into()
        } else {
            "该分组没有此软件可用的文本模型".into()
        });
    }
    Ok((group, source, key, created, models))
}

fn persist_prepared(
    state: &AppState,
    account: &creds::RelayAccount,
    group: sub2api::Group,
    source: AppType,
    key: String,
    created: bool,
    models: Vec<String>,
) -> Result<PreparedGroup, String> {
    let tables = crate::relay::remote_config::model_selection_tables();
    let pick_app = if matches!(source, AppType::ClaudeDesktop) {
        AppType::Claude
    } else {
        source.clone()
    };
    let picked = model_selection::pick_tier_models_with(&pick_app, Some(&models), &tables);
    let preferred = picked.main.trim_end_matches("[1m]");
    let model = models
        .iter()
        .find(|m| m.as_str() == preferred)
        .unwrap_or(&models[0])
        .clone();
    let id = managed::provider_id_for(SITE, account.account_id, group.id);
    let settings = provider_config::settings_config_with_roles_and_models(
        &source,
        &key,
        &group.name,
        &sub2api::base_url_for(&source, SITE, &account.api_base_url),
        &model,
        picked.claude_roles,
        Some(&models),
        provider_config::ProvisionStyle::default(),
    )
    .ok_or("不能生成此软件的配置")?;
    let mut provider = state
        .db
        .get_provider_by_id(&id, source.as_str())
        .map_err(|e| e.to_string())?
        .unwrap_or_else(|| {
            Provider::with_id(
                id.clone(),
                group.name.clone(),
                settings.clone(),
                Some(SITE.into()),
            )
        });
    // This prepares the selected provider in the vault only, never a live client file.
    // Keep an existing explicit model selection if it is still in the actual catalog.
    let old_model = provider_config::selected_model(&source, &provider.settings_config)
        .map(|m| m.trim_end_matches("[1m]").to_string())
        .filter(|m| models.contains(m));
    provider.settings_config = settings;
    if let Some(old_model) = old_model {
        if let Ok(selected) = provider_config::select_env_model(
            &source,
            &provider.settings_config,
            &old_model,
            &tables,
        ) {
            provider.settings_config = selected;
        }
    }
    provider.name = group.name;
    provider.category = Some("aggregator".into());
    provider.meta = Some(ProviderMeta {
        api_format: matches!(source, AppType::Codex).then(|| "openai_responses".into()),
        loongport_account_id: account.account_id,
        loongport_group: Some(LoongportGroupIdentity {
            id: group.id.to_string(),
            name: provider.name.clone(),
        }),
        ..Default::default()
    });
    provider.available_models = Some(models.clone());
    super::model_sync::prepare(&source, &mut provider)?;
    state
        .db
        .save_provider(source.as_str(), &provider)
        .map_err(|e| e.to_string())?;
    state
        .db
        .set_available_models(source.as_str(), &id, &models)
        .map_err(|e| e.to_string())?;
    Ok(PreparedGroup {
        provider_id: id,
        source_app: source.as_str().into(),
        models,
        model,
        key_created: created,
        model_categories: BTreeMap::new(),
        categories: vec![],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soloapi_messages_gate_uses_server_permission_not_model_names() {
        let mut group: sub2api::Group =
            serde_json::from_value(serde_json::json!({"id":33,"platform":"openai"})).unwrap();
        for permission in [None, Some(false)] {
            group.allow_messages_dispatch = permission;
            assert!(!group_targets(&group).contains(&"claude".into()));
            assert!(!group_targets(&group).contains(&"claude-desktop".into()));
            assert!(group_targets(&group).contains(&"codex".into()));
        }
        group.allow_messages_dispatch = Some(true);
        assert!(group_targets(&group).contains(&"claude".into()));
        for platform in ["anthropic", "grok", "deepseek", "kimi", "zhipu", "minimax"] {
            group.platform = platform.into();
            group.allow_messages_dispatch = Some(false);
            assert!(group_targets(&group).contains(&"claude".into()));
            assert!(group_targets(&group).contains(&"claude-desktop".into()));
        }
    }

    #[test]
    fn susuan_alias_keeps_accounts_separate_and_preserves_legacy_provider_identity() {
        let account = |id, owner, origin: &str| creds::RelayAccount {
            id,
            account_id: Some(owner),
            site_origin: origin.into(),
            site_name: "test".into(),
            backend_kind: creds::BackendKind::Sub2Api,
            api_base_url: format!("{SITE}/v1"),
            account_label: "test".into(),
            login_identifier: "test@example.invalid".into(),
            auth_token: "test-only".into(),
            refresh_token: None,
            token_expires_at: None,
            user_agent: None,
            cf_clearance: None,
            pricing_synced_at: None,
            sort_index: 0,
        };
        let legacy = account(1, 7, SITE);
        let current = account(3, 7, WEBSITE);
        let other = account(2, 8, SITE);
        let foreign = account(4, 7, "https://susuantoken.com.evil.test");
        let rows = official_accounts(vec![
            legacy.clone(),
            other,
            foreign.clone(),
            current.clone(),
        ]);
        assert_eq!(rows.iter().map(|a| a.id).collect::<Vec<_>>(), vec![3, 2]);
        assert_eq!(client(&current).unwrap().site_origin(), WEBSITE);
        assert!(client(&foreign).is_err());
        let mut expired = current;
        expired.auth_token.clear();
        assert_eq!(official_accounts(vec![legacy, expired])[0].id, 1);
        assert_eq!(SITE, "https://api.soloapi.cc");
        assert_eq!(
            managed::provider_id_for(SITE, Some(7), 33),
            managed::provider_id_for("https://api.soloapi.cc", Some(7), 33)
        );
    }

    #[tokio::test]
    async fn soloapi_on_demand_retries_reuse_only_selected_key_and_never_delete_missing_groups() {
        use std::{
            io::{Read, Write},
            net::{TcpListener, TcpStream},
            sync::{
                atomic::{AtomicBool, Ordering},
                Arc, Mutex,
            },
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let exists = Arc::new(AtomicBool::new(false));
        let visible = Arc::new(AtomicBool::new(true));
        let fail_models = Arc::new(AtomicBool::new(true));
        let stop = Arc::new(AtomicBool::new(false));
        let worker = {
            let (seen, exists, visible, fail_models, stop) = (
                seen.clone(),
                exists.clone(),
                visible.clone(),
                fail_models.clone(),
                stop.clone(),
            );
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let mut stream = stream.unwrap();
                    stream
                        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                        .unwrap();
                    let mut bytes = Vec::new();
                    let mut buf = [0u8; 4096];
                    let (head_end, length) = loop {
                        let n = stream.read(&mut buf).unwrap();
                        assert!(n > 0);
                        bytes.extend_from_slice(&buf[..n]);
                        if let Some(i) = bytes.windows(4).position(|v| v == b"\r\n\r\n") {
                            let header = String::from_utf8_lossy(&bytes[..i]);
                            let len = header
                                .lines()
                                .find_map(|l| {
                                    l.to_ascii_lowercase()
                                        .strip_prefix("content-length:")
                                        .and_then(|s| s.trim().parse::<usize>().ok())
                                })
                                .unwrap_or(0);
                            break (i + 4, len);
                        }
                    };
                    while bytes.len() < head_end + length {
                        let n = stream.read(&mut buf).unwrap();
                        assert!(n > 0);
                        bytes.extend_from_slice(&buf[..n]);
                    }
                    let request = String::from_utf8(bytes).unwrap();
                    let line = request.lines().next().unwrap().to_string();
                    seen.lock().unwrap().push(line.clone());
                    let key = serde_json::json!({"id":91,"key":"sk-fixture","name":"LoongPort/a7/openai/21","status":"active","user_id":7,"group_id":21});
                    let mut status = "200 OK";
                    let data = if line.starts_with("GET /api/v1/groups/available ") {
                        let mut groups = vec![
                            serde_json::json!({"id":22,"name":"Unselected","platform":"openai","status":"active","rate_multiplier":1}),
                        ];
                        if visible.load(Ordering::SeqCst) {
                            groups.push(serde_json::json!({"id":21,"name":"Selected","platform":"openai","status":"active","rate_multiplier":1}));
                        }
                        serde_json::json!(groups)
                    } else if line.starts_with("GET /api/v1/keys?") {
                        serde_json::json!({"items":if exists.load(Ordering::SeqCst) {vec![key]} else {vec![]},"pages":1})
                    } else if line.starts_with("POST /api/v1/keys ") {
                        let body: serde_json::Value =
                            serde_json::from_str(&request[head_end..]).unwrap();
                        assert_eq!(body["group_id"], 21);
                        assert!(request.to_ascii_lowercase().contains("idempotency-key:"));
                        exists.store(true, Ordering::SeqCst);
                        key
                    } else if line.starts_with("GET /v1/models ") {
                        if fail_models.swap(false, Ordering::SeqCst) {
                            status = "503 Service Unavailable";
                        }
                        serde_json::json!({"data":[{"id":"gpt-one"}]})
                    } else {
                        panic!("Unexpected side effect: {line}");
                    };
                    let body = if line.starts_with("GET /v1/models ") {
                        data
                    } else {
                        serde_json::json!({"code":0,"data":data})
                    }
                    .to_string();
                    write!(stream,"HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
                }
            })
        };
        struct Cleanup {
            addr: std::net::SocketAddr,
            stop: Arc<AtomicBool>,
            thread: Option<std::thread::JoinHandle<()>>,
        }
        impl Drop for Cleanup {
            fn drop(&mut self) {
                self.stop.store(true, Ordering::SeqCst);
                let _ = TcpStream::connect(self.addr);
                if let Some(t) = self.thread.take() {
                    let _ = t.join();
                }
            }
        }
        let _cleanup = Cleanup {
            addr,
            stop,
            thread: Some(worker),
        };
        let c = sub2api::Client::new(&format!("http://{addr}"), "test-jwt", Some(7), None, None)
            .unwrap();
        c.list_groups().await.unwrap();
        assert!(!exists.load(Ordering::SeqCst));
        for target in ["claude", "claude-desktop"] {
            assert!(prepare_remote(&c, Some(7), 21, target)
                .await
                .unwrap_err()
                .contains("未开放"));
            assert!(!exists.load(Ordering::SeqCst));
        }
        assert!(seen
            .lock()
            .unwrap()
            .iter()
            .all(|s| s.starts_with("GET /api/v1/groups/available ")));
        assert!(prepare_remote(&c, Some(7), 21, "codex").await.is_err()); // Model GET fails after key creation.
        let (_, _, _, created, models) =
            prepare_remote(&c, Some(7), 21, "workbuddy").await.unwrap();
        assert!(!created);
        assert_eq!(models, vec!["gpt-one"]);
        visible.store(false, Ordering::SeqCst);
        assert!(prepare_remote(&c, Some(7), 21, "codex").await.is_err());
        let seen = seen.lock().unwrap();
        assert_eq!(seen.iter().filter(|s| s.starts_with("POST ")).count(), 1);
        assert!(seen.iter().all(|s| !s.starts_with("DELETE ")));
        assert!(exists.load(Ordering::SeqCst));
    }
    #[test]
    fn soloapi_key_reuse_requires_owner_group_and_live_entitlement() {
        let mut key = sub2api::ApiKey {
            user_id: Some(7),
            group_id: Some(21),
            status: "active".into(),
            key: "sk-test".into(),
            ..Default::default()
        };
        assert!(usable_owned_key(&key, Some(7), 21));
        assert!(!usable_owned_key(&key, Some(8), 21));
        assert!(!usable_owned_key(&key, Some(7), 22));
        key.expires_at = Some(chrono::Utc::now() - chrono::Duration::seconds(1));
        assert!(!usable_owned_key(&key, Some(7), 21));
    }

    #[test]
    fn soloapi_key_catalog_accepts_current_server_window_timestamps() {
        let key:sub2api::ApiKey=serde_json::from_value(serde_json::json!({"id":91,"key":"test","user_id":7,"group_id":21,"status":"active","window_5h_start":"2026-10-22T15:00:00Z","window_1d_start":1792681200,"window_7d_start":null})).unwrap();
        assert_eq!(key.window_5h_start, key.window_1d_start);
        assert_eq!(key.window_7d_start, None);
        assert!(usable_owned_key(&key, Some(7), 21));
    }
    #[test]
    fn soloapi_desktop_catalog_never_exposes_invalid_native_model_ids() {
        let models = vec![
            "gpt-6-sol".into(),
            "claude-sonnet-4-6".into(),
            "gpt-image-2".into(),
        ];
        assert_eq!(
            target_models("claude-desktop", &models),
            vec!["claude-sonnet-4-6"]
        );
        assert_eq!(target_models("workbuddy", &models).len(), 2);
        assert!(source_for("codex", "gemini").is_err());
        assert!(source_for("claude", "openai").is_ok());
    }
}
