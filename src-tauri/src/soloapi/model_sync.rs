//! Project one authorized group inventory into each client's native model picker.
//! This module never fetches credentials, guesses model capabilities or writes files.
use crate::{app_config::AppType, provider::Provider};
use serde_json::{json, Value};

pub(super) fn inventory(app: &str, provider: &Provider) -> Result<Vec<String>, String> {
    let models = super::catalog::target_models(
        app,
        provider
            .available_models
            .as_deref()
            .ok_or("尚未取得分组模型列表，请重新同步；现有配置未修改")?,
    );
    if models.is_empty() || models.len() > 4096 {
        return Err("分组模型列表为空或超出支持范围，请重新同步；现有配置未修改".into());
    }
    Ok(models)
}

pub(super) fn prepare(app: &AppType, provider: &mut Provider) -> Result<(), String> {
    let models = inventory(app.as_str(), provider)?;
    match app {
        AppType::Codex => {
            let old = provider.settings_config["modelCatalog"]["models"].as_array();
            let rows: Vec<Value> = models
                .iter()
                .map(|model| {
                    let mut row = old
                        .and_then(|rows| rows.iter().find(|r| r["model"].as_str() == Some(model)))
                        .cloned()
                        .unwrap_or_else(|| json!({"model":model}));
                    // Explicit display names keep this authorized subset from being
                    // optimized away in favor of Codex's unrelated bundled lineup.
                    if row.get("displayName").is_none() {
                        row["displayName"] = json!(model);
                    }
                    row
                })
                .collect();
            provider.settings_config["modelCatalog"] = json!({"models":rows});
        }
        AppType::Claude => {
            provider.settings_config["modelPicker"] = json!({
                "options":models.iter().map(|model| json!({"model":model})).collect::<Vec<_>>(),
                "replaceBuiltInOptions":true
            });
            // Older clients can still use their configured main/role models;
            // the UI explains the version needed for the complete picker.
            provider.settings_config["env"]["CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY"] =
                json!("1");
        }
        _ => {}
    }
    Ok(())
}

fn require_models(
    actual: impl IntoIterator<Item = String>,
    expected: &[String],
) -> Result<(), String> {
    let actual: Vec<String> = actual.into_iter().collect();
    let unique: std::collections::BTreeSet<_> = actual.iter().collect();
    if actual.is_empty()
        || actual.len() != expected.len()
        || unique.len() != actual.len()
        || expected.iter().any(|m| !actual.contains(m))
    {
        return Err("模型列表缺失、重复或未完整写入，请重新同步模型；未标记为接入完成".into());
    }
    Ok(())
}

pub(super) fn verify(
    app: &str,
    files: &[Option<Vec<u8>>],
    expected: &[String],
    selected: &str,
) -> Result<(), String> {
    let selected = selected.trim_end_matches("[1m]");
    if expected.is_empty()
        || !expected
            .iter()
            .any(|m| m == selected.trim_end_matches("[1m]"))
    {
        return Err("所选模型不在已同步目录中，请重新选择分组".into());
    }
    let bytes = |i: usize| {
        files
            .get(i)
            .and_then(|v| v.as_deref())
            .ok_or("模型配置文件不存在，请重新同步")
    };
    let parse = |i| {
        serde_json::from_slice::<Value>(bytes(i)?)
            .map_err(|_| "模型目录 JSON 格式无法读取".to_string())
    };
    match app {
        "codex" => {
            let config: toml::Value =
                toml::from_str(std::str::from_utf8(bytes(0)?).map_err(|_| "配置编码无法读取")?)
                    .map_err(|_| "Codex 配置格式无法读取")?;
            let pointer = config
                .get("model_catalog_json")
                .and_then(toml::Value::as_str)
                .ok_or("Codex 未引用已同步的模型目录，请重新同步")?;
            // Only the confirmed, application-owned catalog is accepted. Never
            // follow a path supplied by a config into an unrelated user file.
            if pointer != crate::codex_config::CC_SWITCH_CODEX_MODEL_CATALOG_FILENAME {
                return Err("Codex 正在使用其他工具的模型目录，请保留备份后重新配置".into());
            }
            let catalog = parse(2)?;
            require_models(
                catalog["models"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|m| m["slug"].as_str().map(str::to_owned)),
                expected,
            )
        }
        "claude" => {
            let config = parse(0)?;
            require_models(
                config["modelPicker"]["options"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|m| m["model"].as_str().map(str::to_owned)),
                expected,
            )?;
            if let Some(allowlist) = config["availableModels"].as_array() {
                if expected
                    .iter()
                    .any(|m| !allowlist.iter().any(|allowed| allowed.as_str() == Some(m)))
                {
                    return Err(
                        "Claude Code 现有模型限制未包含该分组全部模型，已保留限制；请联系支持检查"
                            .into(),
                    );
                }
            }
            Ok(())
        }
        "claude-desktop" => {
            let profile = parse(2)?;
            let rows = profile["inferenceModels"]
                .as_array()
                .ok_or("Claude Desktop 模型列表不存在")?;
            let id = |m: &Value| m.as_str().or_else(|| m["name"].as_str()).map(str::to_owned);
            if rows.first().and_then(id).as_deref() != Some(selected) {
                return Err("Claude Desktop 默认模型与所选模型不一致，未标记为已启用".into());
            }
            require_models(rows.iter().filter_map(id), expected)
        }
        "dsh" => {
            let patch: serde_yaml::Value =
                serde_yaml::from_slice(bytes(0)?).map_err(|_| "DSH 配置格式无法读取")?;
            let rows = patch.as_sequence().ok_or("DSH 配置格式不受支持")?;
            let providers: Vec<_> = rows
                .iter()
                .filter(|r| r["id"].as_str() == Some("llm-pi-ai"))
                .collect();
            if providers.len() != 1 {
                return Err("DSH 模型插件存在重复或缺失，已停止确认".into());
            }
            let providers = &providers[0]["config"]["providers"];
            let defaults: Vec<_> = rows
                .iter()
                .filter(|r| r["id"].as_str() == Some("agent-default-model"))
                .collect();
            if defaults.len() != 1
                || defaults[0]["config"]["provider"].as_str()
                    != Some(super::desktop_formats::DSH_PROVIDER)
                || defaults[0]["config"]["model"].as_str() != Some(selected)
            {
                return Err("DSH 默认模型与所选模型不一致，未标记为已启用".into());
            }
            let mut ids = Vec::new();
            for name in [
                super::desktop_formats::DSH_PROVIDER,
                super::desktop_formats::DSH_AUX_PROVIDER,
            ] {
                ids.extend(
                    providers[name]["models"]
                        .as_sequence()
                        .into_iter()
                        .flatten()
                        .filter_map(|m| m["id"].as_str().map(str::to_owned)),
                );
            }
            require_models(ids, expected)
        }
        "workbuddy" => Ok(()), // Its semantic projection checks every imported entry.
        _ => Err("不支持此软件".into()),
    }
}

pub(super) fn check_code_restrictions(provider: &Provider) -> Result<(), String> {
    let path = crate::config::get_claude_settings_path();
    if !path.exists() {
        return Ok(());
    }
    let value: Value = crate::config::read_json_file(&path)
        .map_err(|_| "无法读取现有 Claude Code 设置，未修改配置")?;
    if let Some(allowlist) = value["availableModels"].as_array() {
        let models = inventory("claude", provider)?;
        if models
            .iter()
            .any(|m| !allowlist.iter().any(|a| a.as_str() == Some(m)))
        {
            return Err(
                "Claude Code 现有模型限制未包含该分组全部模型，已保留原配置；请联系支持检查限制"
                    .into(),
            );
        }
    }
    Ok(())
}

#[cfg(any(windows, test))]
fn code_picker_version_supported(version: &str) -> bool {
    let numbers: Vec<_> = version
        .trim()
        .trim_start_matches('v')
        .split('.')
        .take(3)
        .map(|part| {
            part.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse::<u32>()
        })
        .collect();
    matches!(numbers.as_slice(), [Ok(major), Ok(minor), Ok(patch)] if (*major, *minor, *patch) >= (2,1,242))
}

pub(super) fn require_code_picker_version() -> Result<(), String> {
    #[cfg(windows)]
    {
        let script = r#"$ErrorActionPreference='Stop'; $p=(Get-Command claude.exe,claude.cmd -ErrorAction SilentlyContinue | Select-Object -First 1).Source; if(!$p){$p=Join-Path $env:USERPROFILE '.local\bin\claude.exe'}; $v=''; if(Test-Path -LiteralPath $p){if([IO.Path]::GetExtension($p) -eq '.exe'){$v=[Diagnostics.FileVersionInfo]::GetVersionInfo($p).ProductVersion}; if(!$v){$j=Join-Path (Split-Path -Parent $p) 'node_modules\@anthropic-ai\claude-code\package.json'; if((Test-Path -LiteralPath $j) -and (Get-Item -LiteralPath $j).Length -lt 1048576){$v=(Get-Content -LiteralPath $j -Raw | ConvertFrom-Json).version}}}; Write-Output $v"#;
        let version = super::powershell(script).unwrap_or_default();
        if !code_picker_version_supported(&version) {
            return Err("完整模型菜单需要 Claude Code 2.1.242 或更新版本，当前版本过旧或暂时无法核实。请通过官方安装入口更新后重新检测；原配置未修改。".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    struct TestHome(Option<std::ffi::OsString>);
    impl Drop for TestHome {
        fn drop(&mut self) {
            match &self.0 {
                Some(old) => std::env::set_var("CC_SWITCH_TEST_HOME", old),
                None => std::env::remove_var("CC_SWITCH_TEST_HOME"),
            }
            let _ = crate::settings::reload_settings();
        }
    }
    fn isolated_home(path: &std::path::Path) -> TestHome {
        let guard = TestHome(std::env::var_os("CC_SWITCH_TEST_HOME"));
        std::env::set_var("CC_SWITCH_TEST_HOME", path);
        crate::settings::reload_settings().unwrap();
        guard
    }
    #[test]
    #[serial_test::serial]
    fn soloapi_model_sync_native_codex_writer_creates_referenced_complete_catalog() {
        let temp = tempfile::tempdir().unwrap();
        let _home = isolated_home(temp.path());
        let _db = crate::secrets::testing::initialize_database().unwrap();
        let mut provider = Provider::with_id(
            "test".into(),
            "Group".into(),
            json!({
                "auth":{"OPENAI_API_KEY":"test-only"},
                "config":"model = 'gpt-one'\nmodel_provider = 'custom'\n[model_providers.custom]\nname = 'Test'\nbase_url = 'https://api.soloapi.cc/v1'\nwire_api = 'responses'\n"
            }),
            Some("https://api.soloapi.cc".into()),
        );
        provider.available_models = Some(vec!["gpt-one".into(), "gpt-two".into()]);
        prepare(&AppType::Codex, &mut provider).unwrap();
        crate::codex_config::write_codex_provider_live_with_catalog(
            &provider.settings_config,
            None,
            &provider.settings_config["auth"],
            provider.settings_config["config"].as_str(),
            crate::codex_config::CodexCatalogToolProfile::NativeResponses,
            Some(&provider),
        )
        .unwrap();
        let paths = super::super::paths::current_files(&AppType::Codex).unwrap();
        assert!(paths
            .iter()
            .all(|p| p.starts_with(temp.path().canonicalize().unwrap())));
        let files: Vec<_> = paths.iter().map(|p| std::fs::read(p).ok()).collect();
        verify(
            "codex",
            &files,
            provider.available_models.as_ref().unwrap(),
            "gpt-one",
        )
        .unwrap();
    }
    #[test]
    #[serial_test::serial]
    fn soloapi_model_sync_code_live_writer_retains_hooks_and_replaces_stale_picker() {
        let temp = tempfile::tempdir().unwrap();
        let _home = isolated_home(temp.path());
        let _db = crate::secrets::testing::initialize_database().unwrap();
        let path = crate::config::get_claude_settings_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, serde_json::to_vec(&json!({"hooks":{"keep":true},"permissions":{"deny":["old-rule"]},"modelPicker":{"options":[{"model":"stale"}]}})).unwrap()).unwrap();
        let mut provider = Provider::with_id(
            "test".into(),
            "Group".into(),
            json!({"env":{"ANTHROPIC_MODEL":"claude-one","ANTHROPIC_AUTH_TOKEN":"test-only","ANTHROPIC_BASE_URL":"https://api.soloapi.cc"}}),
            None,
        );
        provider.available_models = Some(vec!["claude-one".into(), "claude-two".into()]);
        prepare(&AppType::Claude, &mut provider).unwrap();
        crate::services::provider::write_standalone_live_snapshot(&AppType::Claude, &provider)
            .unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let actual: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(actual["hooks"]["keep"], true);
        assert_eq!(actual["permissions"]["deny"], json!(["old-rule"]));
        verify(
            "claude",
            &[Some(bytes)],
            provider.available_models.as_ref().unwrap(),
            "claude-one",
        )
        .unwrap();
        assert_eq!(
            actual["modelPicker"]["options"].as_array().unwrap().len(),
            2
        );
    }
    #[test]
    fn soloapi_model_sync_rejects_incomplete_or_duplicate_catalogs() {
        let expected = vec!["one".into(), "two".into()];
        assert!(require_models(vec!["one".into()], &expected).is_err());
        assert!(require_models(vec!["one".into(), "one".into(), "two".into()], &expected).is_err());
        assert!(require_models(vec!["two".into(), "one".into()], &expected).is_ok());
        assert!(require_models(
            vec!["one".into(), "two".into(), "unauthorized".into()],
            &expected
        )
        .is_err());
    }
    #[test]
    fn soloapi_model_sync_code_menu_requires_a_supported_client_version() {
        for v in ["2.1.242", "v2.1.280", "2.2.0", "3.0.0", "2.1.242.0"] {
            assert!(code_picker_version_supported(v), "{v}");
        }
        for v in ["", "unknown", "2.1.215", "2.1", "2.0.999", "1.99.999"] {
            assert!(!code_picker_version_supported(v), "{v}");
        }
    }
    #[test]
    fn soloapi_model_sync_code_menu_is_authorized_inventory_without_fake_capabilities() {
        let mut provider = Provider::with_id(
            "test".into(),
            "test".into(),
            json!({"env":{},"hooks":{"keep":true}}),
            None,
        );
        provider.available_models = Some(vec![
            "gpt-real".into(),
            "claude-real".into(),
            "gpt-image-2".into(),
        ]);
        prepare(&AppType::Claude, &mut provider).unwrap();
        assert_eq!(
            provider.settings_config["modelPicker"]["options"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(provider.settings_config["hooks"]["keep"], true);
        assert!(provider.settings_config["modelPicker"]["options"][0]
            .get("behavesAs")
            .is_none());
        let file = serde_json::to_vec(&provider.settings_config).unwrap();
        assert!(verify(
            "claude",
            &[Some(file)],
            &["claude-real".into(), "gpt-real".into()],
            "gpt-real"
        )
        .is_ok());
    }
    #[test]
    fn soloapi_model_sync_codex_requires_owned_pointer_and_complete_slugs() {
        let config = format!(
            "model='one'\nmodel_catalog_json='{}'\n",
            crate::codex_config::CC_SWITCH_CODEX_MODEL_CATALOG_FILENAME
        )
        .into_bytes();
        let catalog =
            serde_json::to_vec(&json!({"models":[{"slug":"one"},{"slug":"two"}]})).unwrap();
        let mut files = vec![Some(config), None, Some(catalog)];
        let models = vec!["one".into(), "two".into()];
        verify("codex", &files, &models, "one").unwrap();
        files[0] = Some(
            b"model='one'\nmodel_catalog_json='other/loongport-model-catalog.json'\n".to_vec(),
        );
        assert!(verify("codex", &files, &models, "one").is_err());
    }
    #[test]
    fn soloapi_model_sync_dsh_imports_complete_mixed_inventory_and_preserves_default() {
        let models = vec!["gpt-one".into(), "gpt-two".into(), "gemini-three".into()];
        let (patch, keys) = super::super::desktop_formats::dsh_models(
            None, None, &models, "gpt-two", "test-key", "codex",
        )
        .unwrap();
        let value: serde_yaml::Value = serde_yaml::from_slice(&patch).unwrap();
        let providers = &value[0]["config"]["providers"];
        assert_eq!(
            providers[super::super::desktop_formats::DSH_PROVIDER]["api"].as_str(),
            Some("openai-responses")
        );
        assert_eq!(
            providers[super::super::desktop_formats::DSH_AUX_PROVIDER]["api"].as_str(),
            Some("openai-completions")
        );
        let files = vec![Some(patch), Some(keys)];
        assert!(verify("dsh", &files, &models, "gpt-two").is_ok());
        assert!(verify("dsh", &files, &models, "gpt-one").is_err());
        let (patch, keys) = super::super::desktop_formats::dsh_models(
            files[0].as_deref(),
            files[1].as_deref(),
            &models,
            "gemini-three",
            "rotated-test",
            "codex",
        )
        .unwrap();
        assert!(verify("dsh", &[Some(patch), Some(keys)], &models, "gemini-three").is_ok());
    }
    #[test]
    fn soloapi_model_sync_dsh_gemini_group_aliases_keep_the_group_protocol() {
        let models = vec!["deployment-one".into(), "deployment-two".into()];
        let (patch, keys) = super::super::desktop_formats::dsh_models(
            None,
            None,
            &models,
            "deployment-two",
            "test-key",
            "gemini",
        )
        .unwrap();
        let value: serde_yaml::Value = serde_yaml::from_slice(&patch).unwrap();
        let providers = &value[0]["config"]["providers"];
        let provider = &providers[super::super::desktop_formats::DSH_PROVIDER];
        assert_eq!(provider["api"].as_str(), Some("openai-completions"));
        assert_eq!(provider["models"].as_sequence().unwrap().len(), 2);
        assert!(providers
            .get(super::super::desktop_formats::DSH_AUX_PROVIDER)
            .is_none());
        verify("dsh", &[Some(patch), Some(keys)], &models, "deployment-two").unwrap();
    }
    #[test]
    fn soloapi_model_sync_empty_inventory_cannot_erase_a_working_configuration() {
        let mut provider = Provider::with_id(
            "test".into(),
            "test".into(),
            json!({"env":{},"modelPicker":{"options":[{"model":"keep"}]}}),
            None,
        );
        let before = provider.settings_config.clone();
        assert!(prepare(&AppType::Claude, &mut provider).is_err());
        provider.available_models = Some(vec![]);
        assert!(prepare(&AppType::Claude, &mut provider).is_err());
        assert_eq!(provider.settings_config, before);
    }
}
