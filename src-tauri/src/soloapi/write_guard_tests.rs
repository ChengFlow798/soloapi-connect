//! Running-client regressions use isolated files and an in-process probe result.
//! No real client process is started, stopped, or inspected by these tests.
use std::{cell::Cell, ffi::OsString, sync::Arc};

use crate::{app_config::AppType, store::AppState};
use serde_json::json;
use serial_test::serial;

thread_local! {
    static RUNNING: Cell<Option<bool>> = const { Cell::new(None) };
}

pub(super) fn running_override() -> Option<bool> {
    RUNNING.get()
}

struct Probe(Option<bool>);
impl Probe {
    fn new(running: bool) -> Self {
        Self(RUNNING.replace(Some(running)))
    }
}
impl Drop for Probe {
    fn drop(&mut self) {
        RUNNING.set(self.0);
    }
}

struct Fixture {
    _dir: tempfile::TempDir,
    previous: Option<OsString>,
    state: AppState,
}
impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let previous = std::env::var_os("CC_SWITCH_TEST_HOME");
        std::env::set_var("CC_SWITCH_TEST_HOME", dir.path());
        let state = AppState::new(Arc::new(
            crate::secrets::testing::initialize_database().unwrap(),
        ))
        .unwrap();
        Self {
            _dir: dir,
            previous,
            state,
        }
    }

    fn seed_codex(&self) -> std::path::PathBuf {
        let path = crate::codex_config::get_codex_config_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            "# preserved\nmodel = 'existing'\n[mcp_servers.demo]\ncommand = 'old'\n",
        )
        .unwrap();
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        match &self.previous {
            Some(value) => std::env::set_var("CC_SWITCH_TEST_HOME", value),
            None => std::env::remove_var("CC_SWITCH_TEST_HOME"),
        }
    }
}

#[test]
#[serial]
fn running_codex_blocks_all_mcp_file_writers() {
    let fixture = Fixture::new();
    let path = fixture.seed_codex();
    let before = std::fs::read(&path).unwrap();
    let _probe = Probe::new(true);
    assert!(crate::mcp::sync_enabled_to_codex(&Default::default()).is_err());
    assert!(crate::mcp::sync_single_server_to_codex(
        &Default::default(),
        "demo",
        &json!({"command":"new"})
    )
    .is_err());
    assert!(crate::mcp::remove_server_from_codex("demo").is_err());
    assert_eq!(std::fs::read(path).unwrap(), before);
}

#[test]
#[serial]
fn blocked_mcp_edits_preserve_database_selection() {
    use crate::services::McpService;
    let fixture = Fixture::new();
    let path = fixture.seed_codex();
    let before = std::fs::read(&path).unwrap();
    let server: crate::app_config::McpServer = serde_json::from_value(json!({
        "id":"demo", "name":"Original", "server":{"command":"old"}, "apps":{"codex":true}
    }))
    .unwrap();
    fixture.state.db.save_mcp_server(&server).unwrap();
    let expected = serde_json::to_value(fixture.state.db.get_all_mcp_servers().unwrap()).unwrap();
    let _probe = Probe::new(true);
    let mut edited = server.clone();
    edited.name = "Changed".into();
    edited.apps.codex = false;
    assert!(McpService::upsert_server(&fixture.state, edited).is_err());
    assert!(McpService::toggle_app(&fixture.state, "demo", AppType::Codex, false).is_err());
    assert!(McpService::delete_server(&fixture.state, "demo").is_err());
    assert_eq!(
        serde_json::to_value(fixture.state.db.get_all_mcp_servers().unwrap()).unwrap(),
        expected
    );
    assert_eq!(std::fs::read(path).unwrap(), before);
}

#[test]
#[serial]
fn closed_codex_can_update_and_remove_mcp_without_losing_other_config() {
    let fixture = Fixture::new();
    let path = fixture.seed_codex();
    let _probe = Probe::new(false);
    crate::mcp::sync_single_server_to_codex(&Default::default(), "demo", &json!({"command":"new"}))
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("new"));
    crate::mcp::remove_server_from_codex("demo").unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let config: toml_edit::DocumentMut = text.parse().unwrap();
    assert_eq!(config["model"].as_str(), Some("existing"));
    assert!(text.contains("# preserved"));
    assert!(config
        .get("mcp_servers")
        .and_then(|servers| servers.get("demo"))
        .is_none());
}

#[tokio::test]
#[serial]
async fn unscoped_legacy_proxy_backup_is_refused_even_after_client_is_closed() {
    let fixture = Fixture::new();
    let path = fixture.seed_codex();
    let before = std::fs::read(&path).unwrap();
    let db = &fixture.state.db;
    super::backup::before_write(db.secret_session(), &AppType::Codex).unwrap();
    let mut config = db.get_proxy_config_for_app("codex").await.unwrap();
    config.enabled = true;
    db.update_proxy_config_for_app(config).await.unwrap();
    db.save_live_backup(
        "codex",
        &json!({"config":"model = 'saved'\n","auth":{}}).to_string(),
    )
    .await
    .unwrap();
    let running = Probe::new(true);
    assert!(super::prepare_direct(&fixture.state, &AppType::Codex)
        .await
        .is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert!(db.get_proxy_config_for_app("codex").await.unwrap().enabled);
    drop(running);
    let _closed = Probe::new(false);
    let error = super::prepare_direct(&fixture.state, &AppType::Codex)
        .await
        .unwrap_err();
    assert!(error.contains("没有配置目录"));
    assert!(db.get_proxy_config_for_app("codex").await.unwrap().enabled);
    assert!(db.get_live_backup("codex").await.unwrap().is_some());
    assert_eq!(std::fs::read(path).unwrap(), before);
}

#[tokio::test]
#[serial]
async fn running_codex_blocks_proxy_activation_before_side_effects() {
    let fixture = Fixture::new();
    let path = fixture.seed_codex();
    let before = std::fs::read(&path).unwrap();
    let service = &fixture.state.proxy_service;
    let _probe = Probe::new(true);
    assert!(service.set_takeover_for_app("codex", true).await.is_err());
    assert!(service.set_failover_for_app("codex", true).await.is_err());
    assert!(service.start_with_takeover().await.is_err());
    assert!(!service.is_running().await);
    assert!(
        !fixture
            .state
            .db
            .get_proxy_config_for_app("codex")
            .await
            .unwrap()
            .enabled
    );
    assert!(fixture
        .state
        .db
        .get_live_backup("codex")
        .await
        .unwrap()
        .is_none());
    assert_eq!(std::fs::read(path).unwrap(), before);
}

#[tokio::test]
#[serial]
async fn blocked_stop_and_port_change_keep_working_proxy_and_backup() {
    let fixture = Fixture::new();
    let path = fixture.seed_codex();
    let before = std::fs::read(&path).unwrap();
    let db = &fixture.state.db;
    let service = &fixture.state.proxy_service;
    let mut config = db.get_proxy_config().await.unwrap();
    config.listen_address = "127.0.0.1".into();
    config.listen_port = 0;
    db.update_proxy_config(config).await.unwrap();
    service.start().await.unwrap();
    let mut app_config = db.get_proxy_config_for_app("codex").await.unwrap();
    app_config.enabled = true;
    db.update_proxy_config_for_app(app_config).await.unwrap();
    db.save_live_backup("codex", "{\"config\":\"original\"}")
        .await
        .unwrap();
    let prior_backup = db
        .get_live_backup("codex")
        .await
        .unwrap()
        .unwrap()
        .original_config;
    let config = db.get_proxy_config().await.unwrap();
    let mut changed = config.clone();
    changed.listen_port = if config.listen_port == 65535 {
        65534
    } else {
        config.listen_port + 1
    };
    let probe = Probe::new(true);
    assert!(service.stop_with_restore().await.is_err());
    assert!(service.set_takeover_for_app("codex", false).await.is_err());
    assert!(service
        .disable_takeover_for_app_sync(&AppType::Codex)
        .is_err());
    assert!(service.update_config(&changed).await.is_err());
    assert!(service.is_running().await);
    assert_eq!(
        db.get_proxy_config().await.unwrap().listen_port,
        config.listen_port
    );
    assert!(db.get_proxy_config_for_app("codex").await.unwrap().enabled);
    assert_eq!(
        db.get_live_backup("codex")
            .await
            .unwrap()
            .unwrap()
            .original_config,
        prior_backup
    );
    assert_eq!(std::fs::read(path).unwrap(), before);
    drop(probe);
    service.stop().await.unwrap();
}
