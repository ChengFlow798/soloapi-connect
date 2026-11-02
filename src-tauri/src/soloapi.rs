//! SoloAPI novice onboarding. Secrets stay in the native provider store.
use crate::{app_config::AppType, error::AppError, store::AppState};
use serde::Serialize;
use serde_json::{json, Value};
use std::{process::Command, time::Duration};
use tauri::State;

mod backup;
mod catalog;
mod codex_runtime;
mod connections;
mod desktop;
mod desktop_formats;
mod launch;
mod model_sync;
pub(crate) mod online_catalog;
mod paths;
mod updater;
mod wallet;
pub(crate) use backup::before_write as backup_before_write;
pub use catalog::*;
pub use connections::*;
pub use launch::*;
pub use updater::*;
pub use wallet::*;

pub(crate) fn selected_desktop_provider(
    provider: &crate::provider::Provider,
    model: &str,
) -> Result<crate::provider::Provider, AppError> {
    if !crate::claude_desktop_config::is_claude_safe_model_id(model) {
        return Err(AppError::Config(
            "当前 Claude Desktop 直连模式不接受此模型名称".into(),
        ));
    }
    let mut selected = provider.clone();
    selected.settings_config =
        crate::relay::model_catalog::select_model(&AppType::ClaudeDesktop, provider, model)?;
    let meta = selected.meta.get_or_insert_with(Default::default);
    meta.claude_desktop_model_routes.clear();
    let models = if provider.available_models.is_some() {
        model_sync::inventory("claude-desktop", provider).map_err(AppError::Config)?
    } else {
        vec![model.to_owned()]
    }; // Retain upstream custom-provider semantics.
    for model in models {
        meta.claude_desktop_model_routes.insert(
            model.clone(),
            crate::provider::ClaudeDesktopModelRoute {
                model,
                label_override: None,
                supports_1m: None,
            },
        );
    }
    crate::claude_desktop_config::validate_direct_provider(&selected)?;
    Ok(selected)
}

/// Additional clients can consume all text protocols exposed by SoloAPI.
#[tauri::command]
pub fn soloapi_desktop_groups(
    state: State<'_, AppState>,
) -> Result<Vec<crate::commands::RelayRow>, String> {
    let mut rows: Vec<crate::commands::RelayRow> = Vec::new();
    for app in [
        AppType::Codex,
        AppType::Claude,
        AppType::Gemini,
        AppType::GrokBuild,
    ] {
        for mut row in crate::commands::list_relays_impl(&state, app).map_err(|e| e.to_string())? {
            if !catalog::official_site(&row.site_origin) {
                continue;
            }
            for tier in &mut row.tiers {
                tier.models.retain(|m| desktop_formats::text_model(m));
            }
            row.tiers.retain(|t| !t.models.is_empty());
            if let Some(existing) = rows.iter_mut().find(|r| r.id == row.id) {
                for tier in row.tiers {
                    if !existing
                        .tiers
                        .iter()
                        .any(|t| t.provider_id == tier.provider_id)
                    {
                        existing.tiers.push(tier);
                    }
                }
            } else {
                rows.push(row);
            }
        }
    }
    Ok(rows)
}
#[cfg(test)]
mod write_guard_tests;

#[tauri::command]
pub async fn soloapi_config_locations(
    app: String,
    manual: Option<Vec<String>>,
) -> Result<paths::Locations, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(kind) = desktop::Kind::parse(&app) {
            if manual.is_some() {
                return Err("此客户端必须先启动后自动识别，不接受手动猜测路径".into());
            }
            return desktop::discover(kind);
        }
        let kind = paths::kind(&app)?;
        if let Some(inputs) = manual {
            Ok(paths::Locations {
                choices: vec![paths::inspect_manual(&kind, inputs)?],
                recommended: Some(0),
                notice:
                    "请从客户端核对该文件属于全局配置，而不是项目配置。不会自动更改系统环境变量。"
                        .into(),
                automatic_scan: false,
            })
        } else {
            paths::discover(&kind)
        }
    })
    .await
    .map_err(|_| "配置位置检测未完成，请重试".to_string())?
}

#[tauri::command]
pub async fn soloapi_confirm_config_location(
    state: State<'_, AppState>,
    app: String,
    directories: Vec<String>,
    client_verified: bool,
) -> Result<String, String> {
    let _guard = paths::ACTION_LOCK.lock().await;
    if let Some(kind) = desktop::Kind::parse(&app) {
        return tauri::async_runtime::spawn_blocking(move || desktop::confirm(kind, directories))
            .await
            .map_err(|_| "位置确认任务未完成")?;
    }
    let kind = paths::kind(&app)?;
    ensure_closed(&kind).map_err(|e| e.to_string())?;
    if !installed(&app)? {
        return Err("请先安装目标客户端".into());
    }
    ensure_legacy_proxy_inactive(&state, &kind).await?;
    let token = tauri::async_runtime::spawn_blocking(move || {
        paths::confirm(&paths::kind(&app)?, directories, client_verified)
    })
    .await
    .map_err(|_| "确认位置未完成，请重试".to_string())??;
    // A previous DB selection is not proof that this location has that provider.
    // Clearing the selection only changes assistant metadata, never client files.
    let reset = state
        .db
        .set_current_provider(kind.as_str(), "")
        .and_then(|_| crate::settings::set_current_provider(&kind, None));
    if let Err(error) = reset {
        paths::forget(&kind);
        return Err(error.to_string());
    }
    Ok(token)
}

#[tauri::command]
pub async fn soloapi_connect_client(
    app_handle: tauri::AppHandle,
    provider_id: String,
    app: String,
    model: Option<String>,
    location_token: String,
    source_app: Option<String>,
) -> Result<Value, String> {
    use tauri::Manager;
    let _guard = paths::ACTION_LOCK.lock().await;
    if let Some(kind) = desktop::Kind::parse(&app) {
        let state = app_handle.state::<AppState>();
        return desktop::connect(
            &state,
            kind,
            &provider_id,
            source_app.as_deref().ok_or("缺少分组来源，请重新选择")?,
            model.as_deref().ok_or("请选择模型")?,
            &location_token,
        );
    }
    let kind = paths::kind(&app)?;
    let state = app_handle.state::<AppState>();
    ensure_closed(&kind).map_err(|e| e.to_string())?;
    if !installed(&app)? {
        return Err("未检测到目标客户端，请先安装后重新检测".into());
    }
    paths::require(&kind, Some(&location_token))?;
    if matches!(kind, AppType::Claude) {
        model_sync::require_code_picker_version()?;
    }
    let mut selected_provider = state
        .db
        .get_provider_by_id(&provider_id, &app)
        .map_err(|e| e.to_string())?
        .ok_or("所选分组已不存在，请刷新分组")?;
    if !crate::relay::is_managed(&provider_id)
        || !selected_provider
            .website_url
            .as_deref()
            .is_some_and(catalog::official_site)
    {
        return Err("只能导入当前站点已授权的分组，请重新选择".into());
    }
    catalog::ensure_provider_account(&state, &selected_provider)?;
    model_sync::prepare(&kind, &mut selected_provider)?;
    if matches!(kind, AppType::Claude) {
        model_sync::check_code_restrictions(&selected_provider)?;
    }
    if matches!(
        kind,
        AppType::Codex | AppType::Claude | AppType::ClaudeDesktop
    ) {
        if let Some(model) = model.as_deref().filter(|model| !model.is_empty()) {
            crate::relay::model_catalog::select_model(&kind, &selected_provider, model)
                .map_err(|e| e.to_string())?;
        }
    }
    ensure_legacy_proxy_inactive(&state, &kind).await?;
    state
        .db
        .save_provider(&app, &selected_provider)
        .map_err(|e| e.to_string())?;
    backup::before_write(state.db.secret_session(), &kind).map_err(|e| e.to_string())?;
    prepare_direct(&state, &kind).await?;
    let result = if model.as_ref().is_some_and(|m| !m.is_empty()) {
        crate::services::application_selection::switch_tier_model_command(
            &app_handle,
            &provider_id,
            kind.clone(),
            model.as_deref().unwrap_or_default(),
            Some(false),
        )
        .await
    } else {
        crate::services::application_selection::switch_tier_command(
            &app_handle,
            &provider_id,
            kind.clone(),
            Some(false),
        )
        .await
    }
    .map_err(|e| e.to_string())?;
    let mut result = serde_json::to_value(result).map_err(|_| "接入结果读取失败")?;
    if result["status"] == "switched" {
        result["writtenFiles"] = json!(paths::read_back(&kind, &location_token)?);
        let provider = state
            .db
            .get_provider_by_id(&provider_id, &app)
            .map_err(|e| e.to_string())?
            .ok_or("配置已写入，但无法记录当前分组")?;
        let selected =
            crate::relay::provider_config::selected_model(&kind, &provider.settings_config)
                .unwrap_or_default();
        if model.as_deref().is_some_and(|requested| {
            requested.trim_end_matches("[1m]") != selected.trim_end_matches("[1m]")
        }) {
            return Err("实际保存的模型与所选模型不一致，未标记为接入完成".into());
        }
        let connection_id = connections::record(
            &state,
            &app,
            &provider,
            &selected,
            paths::current_files(&kind)?,
            None,
        )
        .map_err(|e| format!("配置已写入，但首页记录未保存：{e}"))?;
        result["connectionId"] = json!(connection_id);
        result["modelCount"] = json!(model_sync::inventory(&app, &provider)?.len());
    }
    Ok(result)
}

/// Remove an earlier release's optional proxy takeover only as part of an
/// explicit connection/restoration action, after the client has been closed.
async fn ensure_legacy_proxy_inactive(state: &AppState, kind: &AppType) -> Result<(), String> {
    if kind.supports_local_proxy()
        && (state
            .db
            .get_proxy_config_for_app(kind.as_str())
            .await
            .map_err(|e| e.to_string())?
            .enabled
            || state
                .db
                .get_live_backup(kind.as_str())
                .await
                .map_err(|e| e.to_string())?
                .is_some())
    {
        return Err("检测到旧版代理接管记录，但该记录没有配置目录，不能确认备份归属。请先在旧版本或原配置工具关闭接管并恢复，再重新检测；不要把旧备份写入新目录。".into());
    }
    Ok(())
}

async fn prepare_direct(state: &AppState, kind: &AppType) -> Result<(), String> {
    ensure_closed(kind).map_err(|error| error.to_string())?;
    ensure_legacy_proxy_inactive(state, kind).await?;
    if kind.supports_local_proxy()
        && (state
            .db
            .get_proxy_config_for_app(kind.as_str())
            .await
            .map_err(|e| e.to_string())?
            .enabled
            || state
                .db
                .get_live_backup(kind.as_str())
                .await
                .map_err(|e| e.to_string())?
                .is_some()
            || state
                .proxy_service
                .detect_takeover_in_live_config_for_app(kind))
    {
        state.proxy_service.disable_takeover_for_app_sync(kind)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn soloapi_prepare_direct(state: State<'_, AppState>, app: String) -> Result<(), String> {
    client(&app)?;
    let kind = match app.as_str() {
        "codex" => AppType::Codex,
        "claude" => AppType::Claude,
        _ => AppType::ClaudeDesktop,
    };
    prepare_direct(&state, &kind).await
}

#[tauri::command]
pub async fn soloapi_restore(
    state: State<'_, AppState>,
    app: String,
    location_token: String,
) -> Result<String, String> {
    let _guard = paths::ACTION_LOCK.lock().await;
    if let Some(kind) = desktop::Kind::parse(&app) {
        return desktop::restore(&state, kind, &location_token);
    }
    let kind = match app.as_str() {
        "codex" => AppType::Codex,
        "claude" => AppType::Claude,
        "claude-desktop" => AppType::ClaudeDesktop,
        _ => return Err("不支持恢复此应用".into()),
    };
    paths::require(&kind, Some(&location_token))?;
    ensure_closed(&kind).map_err(|e| e.to_string())?;
    ensure_legacy_proxy_inactive(&state, &kind).await?;
    backup::restore(state.db.secret_session(), &kind).map_err(|e| e.to_string())?;
    state
        .db
        .set_current_provider(&app, "")
        .map_err(|_| "配置已恢复，但界面状态未更新，请重启接入助手")?;
    crate::settings::set_current_provider(&kind, None)
        .map_err(|_| "配置已恢复，但默认供应商状态未更新，请重启接入助手")?;
    connections::forget(&state, &app, &paths::current_files(&kind)?)?;
    Ok("已恢复首次接入前的配置。请重新打开目标软件确认；再次点击接入会重新应用所选分组。".into())
}

#[tauri::command]
pub async fn soloapi_open_codex_for_detection() -> Result<(), String> {
    soloapi_open_client_for_detection("codex".into()).await
}

#[tauri::command]
pub async fn soloapi_open_client_for_detection(app: String) -> Result<(), String> {
    if let Some(kind) = desktop::Kind::parse(&app) {
        return tauri::async_runtime::spawn_blocking(move || desktop::open(kind, None))
            .await
            .map_err(|_| "打开客户端任务未完成")?;
    }
    paths::kind(&app)?;
    let _guard = paths::ACTION_LOCK.lock().await;
    tauri::async_runtime::spawn_blocking(move || {
        if app=="codex" && running("codex")? { return Ok(()); }
        if !installed(&app)? { return Err("请先安装所选客户端，再点击自动识别".into()); }
        #[cfg(windows)]
        {
            let script=match app.as_str() {
                "codex" => r#"$ErrorActionPreference='Stop'; $entry=Get-StartApps | Where-Object {$_.Name -match '^(ChatGPT|Codex)$'} | Select-Object -First 1; if (!$entry) {throw 'not installed'}; Start-Process explorer.exe -WindowStyle Hidden -ArgumentList ('shell:AppsFolder\'+$entry.AppID)"#,
                "claude-desktop" => r#"$ErrorActionPreference='Stop'; $entry=Get-StartApps | Where-Object {$_.Name -eq 'Claude'} | Select-Object -First 1; if($entry){Start-Process explorer.exe -WindowStyle Hidden -ArgumentList ('shell:AppsFolder\'+$entry.AppID)} else {$p=@(($env:LOCALAPPDATA+'\AnthropicClaude\claude.exe'),($env:LOCALAPPDATA+'\Programs\Claude\Claude.exe')) | Where-Object {Test-Path $_} | Select-Object -First 1;if(!$p){throw 'not installed'};Start-Process -FilePath $p}"#,
                _ => r#"$ErrorActionPreference='Stop'; Start-Process powershell.exe -ArgumentList @('-NoProfile','-NoExit','-Command','& { $p=(Get-Command claude.exe,claude.cmd -ErrorAction SilentlyContinue | Select-Object -First 1).Source; if (!$p) {$p=Join-Path $env:USERPROFILE ''.local\bin\claude.exe''}; & $p }')"#,
            };
            powershell(script).map(|_|()).map_err(|_|"未能打开所选软件，请从开始菜单打开一次；助手会继续自动识别，无需查找配置".into())
        }
        #[cfg(not(windows))]
        { Err("此自动定位入口当前仅适配 Windows".into()) }
    }).await.map_err(|_|"自动识别启动任务未完成".to_owned())?
}

#[tauri::command]
pub async fn soloapi_open_client(app: String, location_token: String) -> Result<(), String> {
    let _guard = paths::ACTION_LOCK.lock().await;
    if let Some(kind) = desktop::Kind::parse(&app) {
        return desktop::open(kind, Some(&location_token));
    }
    client(&app)?;
    paths::require(&paths::kind(&app)?, Some(&location_token))?;
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        {
            let script = match app.as_str() {
                "codex" => r#"$ErrorActionPreference='Stop'; $entry=Get-StartApps | Where-Object {$_.Name -match '^(ChatGPT|Codex)$'} | Select-Object -First 1; if (!$entry) {throw 'not installed'}; Start-Process explorer.exe -ArgumentList ('shell:AppsFolder\'+$entry.AppID)"#,
                "claude-desktop" => r#"$ErrorActionPreference='Stop'; $entry=Get-StartApps | Where-Object {$_.Name -eq 'Claude'} | Select-Object -First 1; if ($entry) {Start-Process explorer.exe -ArgumentList ('shell:AppsFolder\'+$entry.AppID)} else {$p=@(($env:LOCALAPPDATA+'\AnthropicClaude\claude.exe'),($env:LOCALAPPDATA+'\Programs\Claude\Claude.exe')) | Where-Object {Test-Path $_} | Select-Object -First 1; if (!$p) {throw 'not installed'}; Start-Process -FilePath $p}"#,
                _ => r#"$ErrorActionPreference='Stop'; Start-Process powershell.exe -ArgumentList @('-NoProfile','-NoExit','-Command','& { $p=(Get-Command claude.exe,claude.cmd -ErrorAction SilentlyContinue | Select-Object -First 1).Source; if (!$p) {$p=Join-Path $env:USERPROFILE ''.local\bin\claude.exe''}; & $p }')"#,
            };
            let mut command=Command::new("powershell.exe");
            command.args(["-NoProfile","-NonInteractive","-Command",script]);
            if app=="codex" {command.env("CODEX_HOME",crate::codex_config::get_codex_config_dir());}
            if app=="claude" {command.env("CLAUDE_CONFIG_DIR",crate::config::get_claude_config_dir());}
            output(command).map(|_| ()).map_err(|_| "未能打开软件，请从开始菜单手动启动；已保存的配置不受影响".to_owned())
        }
        #[cfg(not(windows))]
        {
            let mut command = Command::new("open");
            let name = match app.as_str() { "codex" => if std::path::Path::new("/Applications/ChatGPT.app").exists() {"ChatGPT"} else {"Codex"}, "claude-desktop" => "Claude", _ => "Terminal" };
            command.args(["-a", name]);
            output(command).map(|_| ())
        }
    }).await.map_err(|_| "启动任务失败，请手动启动软件".to_owned())?
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Readiness {
    pub installed: bool,
    pub running: bool,
    pub can_configure: bool,
    pub message: String,
    pub download_url: &'static str,
}

fn client(app: &str) -> Result<(&'static str, &'static str), String> {
    if let Some(kind) = desktop::Kind::parse(app) {
        return Ok((kind.label(), kind.download()));
    }
    match app {
        "codex" => Ok((
            "ChatGPT / Codex",
            "https://apps.microsoft.com/detail/9PLM9XGG6VKS",
        )),
        "claude-desktop" => Ok(("Claude 桌面版", "https://claude.ai/download")),
        "claude" => Ok(("Claude Code", "https://code.claude.com/docs/zh-CN/setup")),
        _ => Err("此向导尚不支持这个应用".into()),
    }
}

// Bounded read-only subprocesses. No shell interpolation of user input.
fn output(mut command: Command) -> Result<String, String> {
    use std::io::Read;
    use std::process::Stdio;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "无法执行安装/进程检查，请检查系统权限后重试".to_string())?;
    let mut stdout = child.stdout.take().ok_or("无法读取检测结果")?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout
            .by_ref()
            .take(512 * 1024)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let bytes = reader
                    .join()
                    .map_err(|_| "检测结果读取失败")?
                    .map_err(|_| "检测结果读取失败")?;
                return if status.success() {
                    Ok(String::from_utf8_lossy(&bytes).trim().to_owned())
                } else {
                    Err("检测未成功，不能确认软件已退出；请重试".into())
                };
            }
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(40))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err("检测超时；请关闭相关软件后重新检测".into());
            }
        }
    }
}

#[cfg(windows)]
fn powershell(script: &str) -> Result<String, String> {
    let mut command = Command::new("powershell.exe");
    // A GUI launched from PowerShell 7 inherits its module directory. Windows
    // PowerShell 5.1 would then load incompatible Security/CimCmdlets modules.
    // Let this child rebuild its own standard module path; do not change the user.
    command.env_remove("PSModulePath");
    // Windows limits the entire command line to 32,767 UTF-16 code units.
    // Runtime readers are larger; keep the source in a temporary script instead.
    if script.encode_utf16().count() > 16_000 {
        use std::io::Write;
        let mut file = tempfile::Builder::new()
            .prefix("soloapi-runtime-")
            .suffix(".ps1")
            .tempfile()
            .map_err(|_| "无法准备进程检测脚本")?;
        file.write_all(b"\xef\xbb\xbf")
            .and_then(|_| file.write_all(script.as_bytes()))
            .and_then(|_| file.flush())
            .map_err(|_| "无法写入进程检测脚本")?;
        // PowerShell's .NET file reader cannot share an open delete-on-close
        // handle on Windows. Retain the TempPath, but close the writer first.
        let path = file.into_temp_path();
        command
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(&path);
        return output(command);
    }
    command.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    output(command)
}

fn running(app: &str) -> Result<bool, String> {
    client(app)?;
    #[cfg(windows)]
    {
        // Include the embedded Codex engine and old/new desktop executable names.
        let script = match app {
            "codex" => "$ErrorActionPreference='Stop'; @(Get-Process -Name ChatGPT,Codex -ErrorAction SilentlyContinue).Count",
            _ => "$ErrorActionPreference='Stop'; @((Get-Process -Name Claude -ErrorAction SilentlyContinue); (Get-CimInstance Win32_Process -Filter \"Name='node.exe'\" | Where-Object { $_.CommandLine -match '@anthropic-ai[\\\\/]claude-code[\\\\/].*cli\\.js' })).Count",
        };
        let count: usize = powershell(script)?
            .parse()
            .map_err(|_| "无法确认运行状态；配置未改动")?;
        Ok(count > 0)
    }
    #[cfg(not(windows))]
    {
        let mut command = Command::new("ps");
        command.args(["-A", "-o", "comm="]);
        let names = output(command)?;
        Ok(names.lines().any(|name| {
            let name = name.to_ascii_lowercase();
            if app == "codex" {
                name.contains("codex") || name.contains("chatgpt")
            } else {
                name.contains("claude")
            }
        }))
    }
}

fn installed(app: &str) -> Result<bool, String> {
    client(app)?;
    #[cfg(windows)]
    {
        let script = match app {
            "codex" => "$ErrorActionPreference='Stop'; [bool]((Get-AppxPackage -Name OpenAI.Codex) -or (Get-StartApps | Where-Object { $_.Name -match '^(Codex|ChatGPT)$' }))",
            "claude-desktop" => "$ErrorActionPreference='Stop'; [bool]((Get-AppxPackage -Name 'Claude') -or (Get-StartApps | Where-Object { $_.Name -eq 'Claude' }) -or (Test-Path ($env:LOCALAPPDATA+'\\AnthropicClaude\\claude.exe')) -or (Test-Path ($env:LOCALAPPDATA+'\\Programs\\Claude\\Claude.exe')))",
            _ => "$ErrorActionPreference='Stop'; [bool]((Get-Command claude -ErrorAction SilentlyContinue) -or (Test-Path ($env:USERPROFILE+'\\.local\\bin\\claude.exe')) -or (Test-Path ($env:APPDATA+'\\npm\\claude.cmd')))",
        };
        match powershell(script)?.as_str() {
            "True" => Ok(true),
            "False" => Ok(false),
            _ => Err("安装检测未返回有效结果".into()),
        }
    }
    #[cfg(not(windows))]
    {
        let home = crate::config::get_home_dir();
        Ok(match app {
            "codex" => {
                std::path::Path::new("/Applications/ChatGPT.app").exists()
                    || std::path::Path::new("/Applications/Codex.app").exists()
            }
            "claude-desktop" => std::path::Path::new("/Applications/Claude.app").exists(),
            _ => {
                home.join(".local/bin/claude").exists()
                    || std::path::Path::new("/usr/local/bin/claude").exists()
            }
        })
    }
}

fn require_closed(is_running: Result<bool, String>) -> Result<(), AppError> {
    match is_running {
        Ok(false) => Ok(()),
        Ok(true) => Err(AppError::Config(
            "软件仍在运行。请先保存工作，从托盘或应用菜单完全退出，再点击重新检测。配置未改动。"
                .into(),
        )),
        Err(error) => Err(AppError::Config(error)),
    }
}

/// Called at the live-config boundary as well as the wizard: UI state is not authority.
pub fn ensure_closed(app: &AppType) -> Result<(), AppError> {
    if !matches!(
        app,
        AppType::Codex | AppType::ClaudeDesktop | AppType::Claude
    ) {
        return Ok(());
    }
    #[cfg(test)]
    if let Some(is_running) = write_guard_tests::running_override() {
        return require_closed(Ok(is_running));
    }
    // Upstream isolated tests use a temporary home. This escape is absent in release builds.
    if cfg!(debug_assertions) && std::env::var_os("CC_SWITCH_TEST_HOME").is_some() {
        return Ok(());
    }
    require_closed(running(app.as_str()))
}

#[tauri::command]
pub async fn soloapi_preflight(app: String) -> Result<Readiness, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(kind)=desktop::Kind::parse(&app){return desktop::preflight(kind);}
        let (label, download_url) = client(&app)?;
        let running = running(&app)?;
        let installed = if app=="codex" {running || installed(&app)?} else {installed(&app)?};
        let version_error = if app=="claude" && installed { model_sync::require_code_picker_version().err() } else { None };
        let message = if let Some(error) = version_error.as_ref() { error.clone() } else if !installed {
            format!("尚未检测到 {label}。请先安装，再点击重新检测。")
        } else if running && app != "codex" {
            "检测到 Claude 相关后台进程。助手会先自动定位；定位完成后，请保存工作并完全退出 Claude 桌面版和所有 Claude Code 会话，助手会自动继续。".to_owned()
        } else if running {
            format!("{label} 正在运行。助手会先自动定位配置；定位完成后，请保存工作并完全退出，包括后台进程。")
        } else {
            format!("{label} 已安装且已退出，可以继续确认配置位置。")
        };
        Ok(Readiness {
            installed,
            running,
            can_configure: installed && !running && version_error.is_none(),
            message,
            download_url,
        })
    })
    .await
    .map_err(|_| "检测任务未完成，请重试".to_string())?
}

fn validate_origin(base: &str) -> Result<url::Url, String> {
    let url = url::Url::parse(base).map_err(|_| "服务地址不合法")?;
    if url.scheme() != "https"
        || url.host_str() != Some("api.soloapi.cc")
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("此向导只验证速算通官方接口，请重新获取站点配置".into());
    }
    Ok(url)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    success: bool,
    message: String,
    model: String,
}

#[tauri::command]
pub async fn soloapi_verify(
    state: State<'_, AppState>,
    app: String,
    provider_id: String,
    location_token: Option<String>,
    model: Option<String>,
) -> Result<ProbeResult, String> {
    client(&app)?;
    if let Some(kind) = desktop::Kind::parse(&app) {
        let (base, key, model, wire) = desktop::read_connection(
            kind,
            location_token.as_deref().ok_or("请先完成配置位置确认")?,
            model.as_deref(),
        )?;
        return perform_probe(base, key, model, wire).await;
    }
    let provider = state
        .db
        .get_provider_by_id(&provider_id, &app)
        .map_err(|_| "读取配置失败")?
        .ok_or("请先选择一个 SoloAPI 分组")?;
    let (base, key, model) = if app == "codex" {
        let config = provider
            .settings_config
            .get("config")
            .and_then(Value::as_str)
            .ok_or("缺少 Codex 配置")?;
        let config: toml::Value = toml::from_str(config).map_err(|_| "Codex 配置格式错误")?;
        let id = config
            .get("model_provider")
            .and_then(toml::Value::as_str)
            .ok_or("缺少模型供应商")?;
        let p = config
            .get("model_providers")
            .and_then(|v| v.get(id))
            .ok_or("缺少模型接口")?;
        let base = p
            .get("base_url")
            .and_then(toml::Value::as_str)
            .ok_or("缺少接口地址")?;
        let key = p
            .get("experimental_bearer_token")
            .and_then(toml::Value::as_str)
            .or_else(|| {
                provider
                    .settings_config
                    .pointer("/auth/OPENAI_API_KEY")
                    .and_then(Value::as_str)
            })
            .ok_or("缺少 API Key，请刷新分组")?;
        let model = config
            .get("model")
            .and_then(toml::Value::as_str)
            .ok_or("请选择模型")?;
        (base.to_owned(), key.to_owned(), model.to_owned())
    } else {
        let env = provider
            .settings_config
            .get("env")
            .ok_or("缺少 Claude 配置")?;
        let get = |key| env.get(key).and_then(Value::as_str).map(str::to_owned);
        (
            get("ANTHROPIC_BASE_URL").ok_or("缺少接口地址")?,
            get("ANTHROPIC_AUTH_TOKEN")
                .or_else(|| get("ANTHROPIC_API_KEY"))
                .ok_or("缺少 API Key")?,
            get("ANTHROPIC_MODEL").ok_or("请选择模型")?,
        )
    };
    perform_probe(
        base,
        key,
        model,
        if app == "codex" { "codex" } else { "claude" },
    )
    .await
}

async fn perform_probe(
    base: String,
    key: String,
    model: String,
    app: &str,
) -> Result<ProbeResult, String> {
    validate_origin(&base)?;
    let model = if app == "codex" {
        model
    } else {
        crate::proxy::model_mapper::strip_one_m_suffix_for_upstream(&model).to_owned()
    };
    let (endpoint, body) = if app == "chat" {
        (
            format!("{}/chat/completions", base.trim_end_matches('/')),
            json!({"model":model,"messages":[{"role":"user","content":"Reply only OK."}],"max_tokens":32,"stream":false}),
        )
    } else if app == "codex" {
        (
            format!("{}/responses", base.trim_end_matches('/')),
            json!({"model":model,"input":[{"role":"user","content":[{"type":"input_text","text":"Reply only OK."}]}],"stream":true,"store":false}),
        )
    } else {
        (
            format!(
                "{}/v1/messages",
                base.trim_end_matches('/').trim_end_matches("/v1")
            ),
            json!({"model":model,"max_tokens":16,"messages":[{"role":"user","content":"Reply only OK."}]}),
        )
    };
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(45))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "网络初始化失败")?;
    let mut response = client
        .post(endpoint)
        .bearer_auth(&key)
        .header("x-api-key", &key)
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send()
        .await
        .map_err(|_| "连接失败或超时，请检查网络和站点状态后重试")?;
    let status = response.status().as_u16();
    if status != 200 {
        let message = match status {
            401 => "密钥失效，请重新登录并刷新分组",
            402 => "余额或套餐额度不足，请先在站点充值",
            403 => "该分组暂无使用权限，请检查套餐和密钥",
            429 => "额度、并发或频率达到限制，请稍后重试",
            500..=599 => "上游暂时不可用，请稍后重试或更换分组",
            _ => "调用未通过，请检查模型权限与站点状态",
        };
        return Ok(ProbeResult {
            success: false,
            message: format!("{message}（HTTP {status}）"),
            model,
        });
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "响应中断，请重试")? {
        if bytes.len() + chunk.len() > 1024 * 1024 {
            return Err("验证响应过大，已停止读取".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let success = response_completed(app, &bytes);
    Ok(ProbeResult {
        success,
        model,
        message: if success {
            "API 已完成一次真实调用。现在重新打开目标软件，新建对话并发送“你好”完成最后确认。"
                .into()
        } else {
            "接口有响应，但未收到完整模型结果；尚未通过验证，请重试。".into()
        },
    })
}

fn response_completed(app: &str, bytes: &[u8]) -> bool {
    if app == "chat" {
        return serde_json::from_slice::<Value>(bytes)
            .ok()
            .is_some_and(|v| {
                v["choices"][0]["message"]["content"]
                    .as_str()
                    .is_some_and(|text| !text.trim().is_empty())
                    && v["choices"][0]["finish_reason"].as_str().is_some()
            });
    }
    if app != "codex" {
        return serde_json::from_slice::<Value>(bytes)
            .ok()
            .is_some_and(|v| {
                v["type"] == "message" && v["content"].as_array().is_some_and(|c| !c.is_empty())
            });
    }
    String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|line| line.strip_prefix("data:"))
        .filter_map(|data| serde_json::from_str::<Value>(data.trim()).ok())
        .any(|event| {
            event["type"] == "response.completed" && event["response"]["status"] == "completed"
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    fn long_runtime_reader_does_not_exceed_windows_command_line_limit() {
        let script = format!("Write-Output 'reader-ok'\n# {}", "x".repeat(40_000));
        assert_eq!(powershell(&script).unwrap(), "reader-ok");
    }
    #[cfg(windows)]
    #[test]
    fn windows_powershell_uses_compatible_security_module() {
        assert_eq!(
            powershell("$ErrorActionPreference='Stop'; Import-Module Microsoft.PowerShell.Security; (Get-Command Get-AuthenticodeSignature).Module.Version.Major").unwrap(),
            "3"
        );
    }
    #[test]
    fn refuses_running_and_unknown_process_state() {
        assert!(require_closed(Ok(true)).is_err());
        assert!(require_closed(Err("timeout".into())).is_err());
        assert!(require_closed(Ok(false)).is_ok());
    }
    #[test]
    fn never_sends_soloapi_keys_to_other_origins() {
        for base in [
            "https://api.soloapi.cc.evil.test/v1",
            "http://api.soloapi.cc",
            "https://user@api.soloapi.cc",
            "https://api.soloapi.cc:1234",
            "https://api.soloapi.cc?key=x",
        ] {
            assert!(validate_origin(base).is_err());
        }
        assert!(validate_origin("https://api.soloapi.cc/v1").is_ok());
    }

    #[test]
    #[serial_test::serial]
    fn soloapi_claude_desktop_selection_writes_selected_model_and_rolls_back_failed_commit() {
        struct Home(Option<std::ffi::OsString>);
        impl Drop for Home {
            fn drop(&mut self) {
                match &self.0 {
                    Some(v) => std::env::set_var("CC_SWITCH_TEST_HOME", v),
                    None => std::env::remove_var("CC_SWITCH_TEST_HOME"),
                }
                let _ = crate::settings::reload_settings();
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let _home = Home(std::env::var_os("CC_SWITCH_TEST_HOME"));
        std::env::set_var("CC_SWITCH_TEST_HOME", temp.path());
        crate::settings::reload_settings().unwrap();
        let db = std::sync::Arc::new(crate::secrets::testing::initialize_database().unwrap());
        let state = AppState::new(db).unwrap();
        crate::settings::mutate_settings(|s| {
            s.soloapi_desktop_dirs = Some([
                temp.path().join("normal").to_string_lossy().into_owned(),
                temp.path().join("threep").to_string_lossy().into_owned(),
            ])
        })
        .unwrap();
        let provider = crate::provider::Provider::with_id(
            "desktop-test".into(),
            "Test".into(),
            json!({
                "env":{"ANTHROPIC_BASE_URL":"https://api.soloapi.cc","ANTHROPIC_AUTH_TOKEN":"test-key","ANTHROPIC_MODEL":"claude-sonnet-4-6"},
                "modelCatalog":{"models":[{"model":"claude-sonnet-4-6"},{"model":"claude-opus-4-8"}]}
            }),
            Some("https://api.soloapi.cc".into()),
        );
        state.db.save_provider("claude-desktop", &provider).unwrap();
        let selection = crate::services::application_selection::TierSelection {
            provider_id: provider.id.clone(),
            model: Some("claude-opus-4-8".into()),
        };
        crate::services::application_selection::select_with_commit(
            &state,
            &AppType::ClaudeDesktop,
            &selection,
            || Ok(()),
        )
        .unwrap();
        let paths = crate::claude_desktop_config::soloapi_backup_paths().unwrap();
        let profile: Value = serde_json::from_slice(&std::fs::read(&paths[2]).unwrap()).unwrap();
        assert_eq!(profile["inferenceModels"], json!(["claude-opus-4-8"]));
        let mut managed = state
            .db
            .get_provider_by_id("desktop-test", "claude-desktop")
            .unwrap()
            .unwrap();
        managed.available_models = Some(vec!["claude-sonnet-4-6".into(), "claude-opus-4-8".into()]);
        state.db.save_provider("claude-desktop", &managed).unwrap();
        state
            .db
            .set_available_models(
                "claude-desktop",
                &managed.id,
                managed.available_models.as_ref().unwrap(),
            )
            .unwrap();
        crate::services::application_selection::select_with_commit(
            &state,
            &AppType::ClaudeDesktop,
            &selection,
            || Ok(()),
        )
        .unwrap();
        let profile: Value = serde_json::from_slice(&std::fs::read(&paths[2]).unwrap()).unwrap();
        assert_eq!(
            profile["inferenceModels"],
            json!(["claude-opus-4-8", "claude-sonnet-4-6"])
        );
        let before = std::fs::read(&paths[2]).unwrap();
        let selection = crate::services::application_selection::TierSelection {
            model: Some("claude-sonnet-4-6".into()),
            ..selection
        };
        assert!(crate::services::application_selection::select_with_commit(
            &state,
            &AppType::ClaudeDesktop,
            &selection,
            || Err(AppError::Config("synthetic commit failure".into()))
        )
        .is_err());
        assert_eq!(std::fs::read(&paths[2]).unwrap(), before);
        assert_eq!(
            state
                .db
                .get_provider_by_id("desktop-test", "claude-desktop")
                .unwrap()
                .unwrap()
                .settings_config["env"]["ANTHROPIC_MODEL"],
            "claude-opus-4-8"
        );
        assert!(selected_desktop_provider(&provider, "gpt-not-listed").is_err());
    }
    #[test]
    fn http_200_alone_is_not_a_success() {
        assert!(!response_completed("codex", b"data: [DONE]\n"));
        assert!(!response_completed(
            "codex",
            b"data: {\"type\":\"response.failed\"}\n"
        ));
        assert!(response_completed(
            "codex",
            b"data: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\"}}\n"
        ));
        assert!(!response_completed("claude", b"{\"error\":\"bad key\"}"));
    }
}
