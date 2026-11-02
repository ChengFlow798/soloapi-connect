//! Versioned user-scoped directory. Cached data is display-only; preparing a
//! connection always fetches live authorization and a fresh group projection.
use crate::{error::AppError, relay::creds, store::AppState};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Category {
    pub id: String,
    pub label: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Model {
    pub id: String,
    pub category: String,
    pub targets: Vec<String>,
    #[serde(default)]
    pub protocols: Vec<String>,
    #[serde(default)]
    pub reason: Option<String>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Group {
    pub id: i64,
    pub name: String,
    pub platform: String,
    pub rate_multiplier: f64,
    pub models: Vec<Model>,
    #[serde(default)]
    pub recommended: BTreeMap<String, String>,
    pub status: String,
    #[serde(default)]
    pub issues: Vec<String>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Catalog {
    pub schema_version: u32,
    pub revision: String,
    pub policy_revision: u64,
    pub categories: Vec<Category>,
    pub groups: Vec<Group>,
}

impl Catalog {
    pub fn validate(&self) -> Result<(), AppError> {
        let invalid =
            || AppError::Config("在线接入目录格式不兼容，请刷新或更新助手；原配置保留".into());
        if self.schema_version != 1
            || self.revision.is_empty()
            || self.revision.len() > 128
            || self.categories.is_empty()
            || self.categories.len() > 16
            || self.groups.len() > 1000
        {
            return Err(invalid());
        }
        let mut categories = BTreeSet::new();
        for c in &self.categories {
            if c.id.is_empty()
                || c.id.len() > 40
                || !c
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                || c.label.is_empty()
                || c.label.chars().count() > 40
                || c.label.chars().any(char::is_control)
                || !categories.insert(c.id.as_str())
            {
                return Err(invalid());
            }
        }
        let mut groups = BTreeSet::new();
        for g in &self.groups {
            if g.id <= 0
                || !groups.insert(g.id)
                || !g.rate_multiplier.is_finite()
                || g.rate_multiplier < 0.0
                || g.models.len() > 4096
                || g.name.len() > 512
                || !matches!(g.status.as_str(), "ready" | "empty" | "unavailable")
            {
                return Err(invalid());
            }
            let mut models = BTreeSet::new();
            for m in &g.models {
                if m.id.is_empty()
                    || m.id.len() > 256
                    || m.id.trim() != m.id
                    || m.id.chars().any(char::is_control)
                    || !models.insert(m.id.as_str())
                    || !categories.contains(m.category.as_str())
                    || m.targets.iter().any(|t| {
                        !matches!(
                            t.as_str(),
                            "codex" | "claude" | "claude-desktop" | "workbuddy" | "dsh"
                        )
                    })
                {
                    return Err(invalid());
                }
            }
            for (target, id) in &g.recommended {
                if !g
                    .models
                    .iter()
                    .any(|m| m.id == *id && m.targets.contains(target))
                {
                    return Err(invalid());
                }
            }
        }
        Ok(())
    }
}

impl Group {
    pub fn for_target(&self, target: &str) -> Vec<String> {
        let candidates = self
            .models
            .iter()
            .filter(|m| m.targets.iter().any(|t| t == target))
            .map(|m| m.id.clone())
            .collect::<Vec<_>>();
        super::catalog::target_models(target, &candidates)
    }
    pub fn categories(&self) -> BTreeMap<String, String> {
        self.models
            .iter()
            .map(|m| (m.id.clone(), m.category.clone()))
            .collect()
    }
}

fn cache_key(account: &creds::RelayAccount) -> Option<String> {
    super::catalog::official_site(&account.site_origin)
        .then_some(account.account_id)
        .flatten()
        .map(|id| format!("soloapi_online_catalog_v1:{id}"))
}
pub(super) fn save(
    state: &AppState,
    account: &creds::RelayAccount,
    catalog: &Catalog,
) -> Result<(), String> {
    if catalog.groups.iter().any(|g| g.status == "unavailable") {
        return Ok(());
    }
    let key = cache_key(account).ok_or("账号身份不可用")?;
    let raw = serde_json::to_string(catalog).map_err(|_| "目录缓存生成失败")?;
    if raw.len() > 2 * 1024 * 1024 {
        return Err("在线目录过大".into());
    }
    state.db.set_setting(&key, &raw).map_err(|e| e.to_string())
}
pub(super) fn cached(state: &AppState, account: &creds::RelayAccount) -> Option<Catalog> {
    let raw = state.db.get_setting(&cache_key(account)?).ok()??;
    if raw.len() > 2 * 1024 * 1024 {
        return None;
    }
    let catalog: Catalog = serde_json::from_str(&raw).ok()?;
    catalog.validate().ok()?;
    Some(catalog)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn soloapi_online_catalog_falls_back_only_when_collection_endpoint_is_missing() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        async fn query(
            status: &str,
            body: &str,
            group: Option<i64>,
        ) -> Result<Option<Catalog>, AppError> {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let response=format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
            let worker = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0; 4096];
                let _ = stream.read(&mut request);
                let _ = stream.write_all(response.as_bytes());
            });
            let client = crate::relay::sub2api::Client::new(
                format!("http://{addr}"),
                "fixture-token",
                Some(7),
                None,
                None,
            )
            .unwrap();
            let result = client.connect_catalog(group).await;
            worker.join().unwrap();
            result
        }
        assert!(query("404 Not Found", "missing", None)
            .await
            .unwrap()
            .is_none());
        assert!(query("404 Not Found", "missing", Some(7)).await.is_err());
        assert!(query("403 Forbidden", "not authorized", None)
            .await
            .is_err());
        assert!(query("200 OK",r#"{"code":0,"data":{"schema_version":99,"revision":"r","policy_revision":1,"categories":[{"id":"unknown","label":"待分类"}],"groups":[]}}"#,None).await.is_err());
        assert!(query("200 OK",r#"{"code":0,"data":{"schema_version":1,"revision":"r","policy_revision":1,"categories":[{"id":"unknown","label":"待分类"}],"groups":[]}}"#,None).await.unwrap().is_some());
    }
    #[test]
    fn soloapi_online_category_is_explicit_and_does_not_rename_model_ids() {
        let catalog:Catalog=serde_json::from_value(serde_json::json!({"schema_version":1,"revision":"test","policy_revision":2,"categories":[{"id":"claude","label":"Claude"}],"groups":[{"id":7,"name":"组","platform":"anthropic","rate_multiplier":1,"status":"ready","models":[{"id":"my-company-alias","category":"claude","targets":["claude","claude-desktop"]}]}]})).unwrap();
        catalog.validate().unwrap();
        assert_eq!(
            catalog.groups[0].for_target("claude"),
            vec!["my-company-alias"]
        );
        assert!(catalog.groups[0].for_target("claude-desktop").is_empty());
        assert_eq!(catalog.groups[0].categories()["my-company-alias"], "claude");
        let mut bad = catalog.clone();
        bad.schema_version = 99;
        assert!(bad.validate().is_err());
        let mut bad = catalog;
        bad.groups[0].models[0].targets.push("shell".into());
        assert!(bad.validate().is_err());
    }
}
