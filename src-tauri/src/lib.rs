mod app_config;
mod app_store;
#[cfg(feature = "gui")]
mod auto_launch;
mod claude_desktop_config;
mod claude_mcp;
mod claude_plugin;
/// `loongport-cli` 的一次性配置逻辑（无桌面服务器用户）。独立 bin 入口在
/// `src/bin/loongport_cli.rs`，与 GUI 共享本库——唯源不分叉。
pub mod cli;
#[allow(dead_code)] // Shared upstream compatibility library; only connection commands are exported.
mod codex_config;
#[allow(dead_code)] // Shared upstream compatibility library; only connection commands are exported.
mod codex_history_migration;
mod codex_reasoning;
mod codex_state_db;
#[cfg(feature = "gui")]
#[allow(dead_code)] // Shared upstream compatibility library; only connection commands are exported.
mod commands;
mod config;
mod config_location;
#[allow(dead_code)] // Shared upstream compatibility library; only connection commands are exported.
mod crowd;
#[allow(dead_code)] // Shared upstream compatibility library; only connection commands are exported.
mod database;
mod deeplink;
mod diagnostics;
mod diagnostics_export;
mod error;
mod gemini_config;
mod gemini_mcp;
mod grok_config;
pub mod hermes_config;
#[allow(dead_code)] // Shared upstream compatibility library; only connection commands are exported.
mod init_status;
#[cfg(feature = "gui")]
mod lightweight;
#[cfg(all(target_os = "linux", feature = "gui"))]
mod linux_fix;
#[allow(dead_code)] // Shared upstream compatibility library; only connection commands are exported.
mod maintenance;
mod mcp;
mod model_capabilities;
mod openclaw_config;
mod opencode_config;
mod panic_hook;
mod pi_config;
mod prompt;
mod prompt_files;
mod provider;
#[allow(dead_code)] // Shared upstream compatibility library; only connection commands are exported.
mod proxy;
#[allow(dead_code)] // Shared upstream compatibility library; only connection commands are exported.
mod relay;
/// 异步执行桥：GUI 走 tauri 全局运行时，无 GUI 构建自建 tokio（见模块注释）。
mod rt;
#[allow(dead_code)] // Shared upstream compatibility library; only connection commands are exported.
mod secrets;
#[allow(dead_code)] // Shared upstream compatibility library; only connection commands are exported.
mod services;
#[cfg(feature = "gui")]
pub mod soloapi;
pub use secrets::key_store::{KeyStore, KeyStoreError};
pub use secrets::session::SecretSession;
#[allow(dead_code)] // Shared upstream compatibility library; only connection commands are exported.
mod session_manager;
#[allow(dead_code)] // Shared upstream compatibility library; only connection commands are exported.
mod settings;
mod store;
/// 「支持范围」那张表的真相源 + 钉住各处文档副本的闸。
///
/// **只在测试时编译**：这个模块的全部内容就是那张表与守它的断言，运行期没有任何
/// 消费者。不加 `cfg(test)` 的话 clippy 会把六个常量全报成 `never used`
/// （`-D warnings` 下即编译失败）。
#[cfg(test)]
mod support_matrix;

#[cfg(feature = "gui")]
#[allow(dead_code)] // Shared upstream compatibility library; only connection commands are exported.
mod events;
#[cfg(feature = "gui")]
mod tray;
mod usage_events;
mod usage_script;
mod vendor;

pub use app_config::{AppType, InstalledSkill, McpApps, McpServer, MultiAppConfig, SkillApps};
pub use codex_config::{
    get_codex_auth_path, get_codex_config_path, prepare_codex_provider_live_config,
    read_codex_live_settings, write_codex_live_atomic, write_codex_live_config_atomic,
};
#[cfg(feature = "gui")]
pub use commands::open_provider_terminal;
#[cfg(feature = "gui")]
pub use commands::*;
pub use config::{
    get_claude_mcp_path, get_claude_settings_path, read_json_file, APP_DIR_NAME, DB_FILE_NAME,
};
pub use database::{Database, Profile};
pub use deeplink::{import_provider_from_deeplink, parse_deeplink_url, DeepLinkImportRequest};
pub use error::AppError;
pub use grok_config::get_grok_config_path;
pub use mcp::{
    import_from_claude, import_from_codex, import_from_gemini, import_from_grokbuild,
    remove_server_from_claude, remove_server_from_codex, remove_server_from_gemini,
    remove_server_from_grokbuild, sync_enabled_to_claude, sync_enabled_to_codex,
    sync_enabled_to_gemini, sync_single_server_to_claude, sync_single_server_to_codex,
    sync_single_server_to_gemini, sync_single_server_to_grokbuild,
};
pub use prompt::Prompt;
pub use provider::{Provider, ProviderMeta};
pub use services::{
    profile::{ProfilePayload, ProfileScope, ProfileService},
    provider::reapply_current_codex_official_live,
    skill::{migrate_skills_to_ssot, ImportSkillSelection},
    ConfigService, EndpointLatency, McpService, PromptService, ProviderService, ProxyService,
    SkillService, SpeedtestService,
};
pub use settings::{reload_settings, unlock_settings, update_settings, AppSettings};
pub use store::AppState;

use std::fmt;
#[cfg(feature = "gui")]
#[cfg(target_os = "windows")]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(feature = "gui")]
use std::sync::Arc;
#[cfg(feature = "gui")]
use tauri::RunEvent;
#[cfg(feature = "gui")]
use tauri::{Emitter, Manager};
#[cfg(feature = "gui")]
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

/// 主窗口的 label（`tauri.conf.json` 的 `app.windows[0].label`）。
///
/// 提成常量的理由：`lib.rs` 里有多处按它取窗口，而**全局 `CloseRequested` 回调用它当守卫**
/// —— 那条守卫决定「最小化到托盘」只作用于主窗口。写错一个字母，登录窗关闭时会被
/// `prevent_close` 吃掉、隐藏后仍占 label，用户再点登录就卡死（见 `commands::relay`
/// 里 `do_login` 对残留窗口的处置）。
pub const MAIN_WINDOW_LABEL: &str = "main";

#[cfg(target_os = "windows")]
fn set_windows_app_user_model_id(app: &tauri::AppHandle) {
    let app_id = app.config().identifier.clone();
    let wide_app_id: Vec<u16> = app_id.encode_utf16().chain(std::iter::once(0)).collect();

    let result = unsafe {
        windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(wide_app_id.as_ptr())
    };

    if result < 0 {
        log::warn!("设置 Windows AppUserModelID 失败: 0x{result:08X}");
    } else {
        log::debug!("Windows AppUserModelID 已设置为 {app_id}");
    }
}

pub(crate) struct RedactedUrl<'a> {
    url: &'a str,
    known_secrets: &'a [String],
}

impl fmt::Display for RedactedUrl<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&redact_url_for_log_with_secrets(
            self.url,
            self.known_secrets,
        ))
    }
}

/// 为日志提供惰性 URL 脱敏包装；只有日志实际输出时才解析和重建 URL。
pub(crate) fn url_for_log(url: &str) -> RedactedUrl<'_> {
    RedactedUrl {
        url,
        known_secrets: &[],
    }
}

/// 为持有确切认证材料的调用方提供优先精确匹配、再启发式兜底的 URL 脱敏。
pub(crate) fn url_for_log_with_secrets<'a>(
    url: &'a str,
    known_secrets: &'a [String],
) -> RedactedUrl<'a> {
    RedactedUrl { url, known_secrets }
}

/// 已知密钥参与子串脱敏的最短长度：过短的值(如 "api")当作子串会误伤无关文本，
/// 所以只对足够长、几乎不可能是普通词的值做替换。
const MIN_KNOWN_SECRET_LEN: usize = 8;

/// 唯一的密钥脱敏原语：把字符串里出现的、我们确切握有的密钥值替换为 [REDACTED]。
/// 不做任何“看起来像密钥”的形状猜测——只隐藏已知值，天然收敛、不误伤正常路径。
pub(crate) fn redact_known_secrets(text: &str, known_secrets: &[String]) -> String {
    redact_known_secrets_with_min_length(text, known_secrets, MIN_KNOWN_SECRET_LEN)
}

/// Exact-value redaction for user-visible error text. Unlike URL logging, a
/// short known credential must still be hidden because the result reaches the
/// UI rather than a diagnostic-only path.
pub(crate) fn redact_known_secrets_strict(text: &str, known_secrets: &[String]) -> String {
    redact_known_secrets_with_min_length(text, known_secrets, 1)
}

fn redact_known_secrets_with_min_length(
    text: &str,
    known_secrets: &[String],
    minimum_chars: usize,
) -> String {
    let mut output = text.to_string();
    for secret in known_secrets {
        if secret.chars().count() >= minimum_chars {
            output = output.replace(secret.as_str(), "[REDACTED]");
        }
    }
    output
}

/// 无 scheme 的裸 authority 形态(如 `user:pass@host/path`)剥掉 userinfo：
/// 仅当 `@` 出现在第一个 `/` 之前时才视为凭据。
fn strip_bare_userinfo(input: &str) -> &str {
    let authority_end = input.find('/').unwrap_or(input.len());
    match input[..authority_end].rfind('@') {
        Some(at) => &input[at + 1..],
        None => input,
    }
}

pub(crate) fn redact_url_for_log(url_str: &str) -> String {
    redact_url_for_log_with_secrets(url_str, &[])
}

/// 为日志脱敏 URL：剥掉 userinfo(user:pass@) 与整个 query/fragment，保留
/// scheme/host/port/path 供诊断(如 base_url 配错路径导致 404)，最后再抹掉已知密钥值。
pub(crate) fn redact_url_for_log_with_secrets(url_str: &str, known_secrets: &[String]) -> String {
    let scheme_relative = url_str.starts_with("//");
    let parsed = if scheme_relative {
        url::Url::parse(&format!("https:{url_str}"))
    } else {
        url::Url::parse(url_str)
    };

    let sanitized = match parsed {
        Ok(mut url) if url.has_host() => {
            let _ = url.set_username("");
            let _ = url.set_password(None);
            url.set_query(None);
            url.set_fragment(None);
            let rendered = url.as_str();
            if scheme_relative {
                rendered
                    .strip_prefix("https:")
                    .unwrap_or(rendered)
                    .to_string()
            } else {
                rendered.to_string()
            }
        }
        _ => {
            // 解析失败(相对路径、含裸 userinfo 的非法 URL 等)：丢掉 query/fragment，
            // 尽力剥掉 userinfo，其余原样保留。
            let without_tail = url_str.split(['?', '#']).next().unwrap_or(url_str);
            strip_bare_userinfo(without_tail).to_string()
        }
    };

    redact_known_secrets(&sanitized, known_secrets)
}

/// 只保留 `scheme://host:port`，丢掉 path/query/userinfo。用于我们手里没有任何
/// 已知密钥可脱敏 path 的场景——凭据可能整个内嵌在 base_url 的 path 里，此时
/// 记录 path 无法保证不泄漏，只能退回到 origin。
pub(crate) fn redact_url_origin_for_log(url_str: &str) -> String {
    let scheme_relative = url_str.starts_with("//");
    let parsed = if scheme_relative {
        url::Url::parse(&format!("https:{url_str}"))
    } else {
        url::Url::parse(url_str)
    };

    match parsed {
        Ok(url) if url.has_host() => {
            let authority = &url[url::Position::BeforeHost..url::Position::AfterPort];
            if scheme_relative {
                format!("//{authority}")
            } else {
                format!("{}://{authority}", url.scheme())
            }
        }
        _ => "[invalid target]".to_string(),
    }
}

#[cfg(feature = "gui")]
fn runtime_log_level_allows(level: log::Level, max_level: log::LevelFilter) -> bool {
    max_level.to_level().is_some_and(|maximum| level <= maximum)
}

#[cfg(feature = "gui")]
/// 统一处理 loongport:// 深链接 URL
///
/// - `loongport://connect`：浏览器接力登录（握手页回传），后台验证 + 落库
/// - 其余：按导入深链解析
/// - 向前端发射 `deeplink-import` / `deeplink-error` 事件
/// - 可选：在成功时聚焦主窗口
fn handle_deeplink_url(
    app: &tauri::AppHandle,
    url_str: &str,
    focus_main_window: bool,
    source: &str,
) -> bool {
    if !url_str.starts_with(&format!("{}://", crate::deeplink::APP_SCHEME)) {
        return false;
    }

    // Website navigation is intentionally handled before credential/import links.
    if let Some(result) = crate::soloapi::handle_website_open(app, url_str) {
        if let Err(message) = result {
            log::warn!("Website open link rejected: {message}");
        }
        focus_main(app);
        return true;
    }

    log::info!(
        "✓ Deep link URL detected from {source}: {}",
        url_for_log(url_str)
    );

    // 浏览器接力登录（docs/station-connect 契约）：先于导入解析截走 ——
    // parse_deeplink_url 不认识这个 host，落下去只会变成一条解析错误。
    // 验证要打网络（profile），放后台；窗口照常聚焦让用户看到结果。
    if url_str
        .strip_prefix(&format!("{}://", crate::deeplink::APP_SCHEME))
        .is_some_and(|rest| {
            rest == "connect" || rest.starts_with("connect?") || rest.starts_with("connect/")
        })
    {
        let app_handle = app.clone();
        let owned_url = url_str.to_string();
        tauri::async_runtime::spawn(async move {
            crate::relay::browser_connect::apply_connect(&app_handle, &owned_url).await;
        });
        if focus_main_window {
            focus_main(app);
        }
        return true;
    }

    match crate::deeplink::parse_deeplink_url(url_str) {
        Ok(request) => {
            log::info!(
                "✓ Successfully parsed deep link: resource={}, app={:?}, name={:?}",
                request.resource,
                request.app,
                request.name
            );

            if let Err(e) = app.emit(crate::events::DEEPLINK_IMPORT, &request) {
                log::error!("✗ Failed to emit deeplink-import event: {e}");
            } else {
                log::info!("✓ Emitted deeplink-import event to frontend");
            }

            if focus_main_window {
                focus_main(app);
            }
        }
        Err(e) => {
            log::error!("✗ Failed to parse deep link URL: {e}");

            if let Err(emit_err) = app.emit(
                "deeplink-error",
                serde_json::json!({
                    "url": url_str,
                    "error": e.to_string()
                }),
            ) {
                log::error!("✗ Failed to emit deeplink-error event: {emit_err}");
            }
        }
    }

    true
}

#[cfg(feature = "gui")]
/// 主窗口唤起（去最小化 + 显示 + 聚焦；Linux 另补一次 nudge）。
fn focus_main(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        #[cfg(target_os = "linux")]
        {
            linux_fix::nudge_main_window(window.clone());
        }
        log::info!("✓ Window shown and focused");
    }
}

/// 生图 MCP server 模式的入口（`--mcp-image-gen`），见
/// [`relay::imagegen_mcp`] 的模块文档。
///
/// ## 为什么是这么一个转发函数，而不是把 `mod relay` 改成 `pub`
///
/// 这个 crate 里除 `hermes_config` 外**所有模块都是私有的** —— 那是上游的形状。
/// 为了让 `main.rs` 够到一个函数就把整个 `relay`（12 个子模块、含凭据处理）
/// 公开出去，等于为一行调用扩大了一整片 API 面，而且是在上游文件上留改动
/// （merge 时要重新处理）。
///
/// 一个转发函数只暴露真正要暴露的东西，`main.rs` 那侧读起来也更清楚
/// ——「这个二进制有两种启动方式」正好对应这里的两个 `pub fn`。
pub fn run_imagegen_mcp() -> Result<(), String> {
    let root = config::get_app_config_dir();
    database::vault::preflight(&root.join(config::DB_FILE_NAME)).map_err(|e| e.to_string())?;
    let session = secrets::session::SecretSession::open_existing(
        &root,
        &secrets::key_store::SystemKeyStore,
        None,
    )
    .map_err(|e| e.to_string())?;
    relay::imagegen_mcp::serve(session).map_err(|error| diagnostics::redact_log_text(&error))
}

/// 启动 MCP server 模式的命令行开关，给 `main.rs` 用。
///
/// **唯一定义在 [`relay::imagegen_mcp::IMAGEGEN_MCP_FLAG`]** —— 写配置的那一侧（装工具时填进
/// `args`）与读参数的这一侧（`main.rs` 的分流判断）必须是同一个字符串，
/// 两处各写一遍字面量迟早分叉，而症状是宿主那边"启动超时"，看不出是拼写问题。
pub use relay::imagegen_mcp::IMAGEGEN_MCP_FLAG;

#[cfg(feature = "gui")]
fn initialize_runtime(
    app: &tauri::AppHandle,
    session: Arc<secrets::session::SecretSession>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Preserve vault/database migrations, but start no unrelated tools or workers.
    let legacy_allowed = session.migration_pending()?;
    secrets::migration::prepare_files(&session, legacy_allowed)?;
    settings::unlock_settings(session.clone())?;
    let migration_config = if session.legacy_json_pending()? {
        let original = secrets::files::OwnedFile::registered("config.json")?.read(&session)?;
        let mut config = crate::app_config::MultiAppConfig::from_legacy_bytes(&original)?;
        config.import_legacy_companions(&original, session.root())?;
        Some(config)
    } else {
        None
    };
    let db = Arc::new(crate::database::Database::init_with_secrets(
        session.clone(),
    )?);
    if let Some(config) = migration_config {
        db.migrate_from_json(&config)?;
        let original = secrets::files::OwnedFile::registered("config.json")?;
        let archive = secrets::files::OwnedFile::registered("config.json.migrated")?;
        archive.write(&session, &original.read(&session)?)?;
        crate::init_status::set_migration_success();
    }
    let app_state = AppState::new(db)?;
    session.complete_migration()?;
    app_state.proxy_service.set_app_handle(app.clone());
    app_state.model_verification.attach_app_handle(app.clone());
    app.manage(app_state);
    app.manage(crate::services::app_update::AppUpdateStage::new());
    settings::mutate_settings(|settings| {
        settings.silent_startup = false;
        settings.minimize_to_tray_on_close = false;
    })?;
    crate::proxy::http_client::init(None)?;
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = window.show();
    }
    Ok(())
}

#[cfg(feature = "gui")]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 设置 panic hook，在应用崩溃时记录日志到 <app_config_dir>/crash.log（默认 ~/.loongport/crash.log）
    panic_hook::setup_panic_hook();

    let mut builder = tauri::Builder::default();

    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            log::info!("=== Single Instance Callback Triggered ===");
            log::debug!("Args count: {}", args.len());
            for (i, arg) in args.iter().enumerate() {
                log::debug!("  arg[{i}]: {}", url_for_log(arg));
            }

            if crate::lightweight::is_lightweight_mode() {
                if let Err(e) = crate::lightweight::exit_lightweight_mode(app) {
                    log::error!("退出轻量模式重建窗口失败: {e}");
                }
            }

            // Check for deep link URL in args (mainly for Windows/Linux command line)
            let mut found_deeplink = false;
            for arg in &args {
                if handle_deeplink_url(app, arg, false, "single_instance args") {
                    found_deeplink = true;
                    break;
                }
            }

            if !found_deeplink {
                log::info!("ℹ No deep link URL found in args (this is expected on macOS when launched via system)");
            }

            // Show and focus window regardless
            if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
                #[cfg(target_os = "linux")]
                {
                    linux_fix::nudge_main_window(window.clone());
                }
            }
        }));
    }

    #[cfg(target_os = "windows")]
    {
        let startup_page_handled = AtomicBool::new(false);
        builder = builder.on_page_load(move |webview, payload| {
            if webview.label() == "main"
                && payload.event() == tauri::webview::PageLoadEvent::Finished
                && payload.url().scheme() != "about"
                && !startup_page_handled.swap(true, Ordering::Relaxed)
            {
                let _ = webview.window().show();
                log::info!("主页面加载完成，主窗口已显示");
            }
        });
    }

    let builder = builder
        // 注册 deep-link 插件（处理 macOS AppleEvent 和其他平台的深链接）
        .plugin(tauri_plugin_deep_link::init())
        // 拦截窗口关闭：根据设置决定是否最小化到托盘
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // **这个回调对每个窗口都生效**（Tauri 把 Builder 级的监听器挂到所有窗口），
                // 而下面那套「最小化到托盘 / 关闭即退出」的语义只对主窗口成立。
                //
                // 不加这道守卫的后果，两条分支各咬一次：
                // - `minimize_to_tray_on_close = true`（默认）：登录窗被 prevent_close + hide，
                //   `Destroyed` 永不触发 ⇒ 等它的 `do_login` 干等满 300 秒超时；而隐藏的窗口
                //   仍占着 label，用户再点登录会命中「已开着就聚焦」的早退，`set_focus` 对不可见
                //   窗口是 no-op ⇒ **登录彻底卡死，只能重启 app**。
                // - `= false`：关一个登录窗把整个 app 退掉。
                //
                // 所以：非主窗口一律放行，让它正常关闭。
                if window.label() != MAIN_WINDOW_LABEL {
                    return;
                }

                // The connection assistant has no background workspace or tray.
                // This also applies to the locked-vault/recovery screen.
                api.prevent_close();
                window.app_handle().exit(0);
            }
        })
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        // 模型对齐告警的系统通知（Rust 侧发送，前端不调用其 JS API）。
        .plugin(tauri_plugin_notification::init())
        // Updater 插件。2026-08-04 接上自己的发布渠道时启用 —— 在此之前有意不注册，
        // 因为上游那套端点与 pubkey 指向 cc-switch 自己的发布源，留着会把 LoongPort
        // 的用户自动升级成 cc-switch。
        //
        // **三样配置缺一不可**（只注册插件会得到一个报错的插件；只配端点则永远检查不到）：
        //   1. 这行注册
        //   2. `tauri.conf.json` 的 `plugins.updater` —— `endpoints` 指向本仓 Releases 的
        //      `latest.json`，`pubkey` 是**我们自己的** minisign 公钥
        //      （key id `4D82BF9D32D1F237`；私钥只在维护者本机与仓库 secret 里）
        //   3. `bundle.createUpdaterArtifacts: true` —— 不开就不出 `.sig`，而
        //      `release.yml` 的 `assemble-latest-json` 正是靠遍历 `.sig` 组装
        //      `latest.json`（没有 .sig ⇒ platforms 为空 ⇒ 那步会跳过上传）
        //
        // ⚠️ **pubkey 换不得**：老版本只认烧在自己二进制里的那把公钥，换了之后用新私钥
        // 签的更新在老客户端上验不过 ⇒ 它们永久收不到更新（与 `relay/remote_config.rs`
        // 那把 Ed25519 公钥同一个性质）。私钥丢了或泄露都是真正的麻烦事。
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(window_state_flags())
                // ⚠️ **登录窗不进状态跟踪**（2026-08-03 实测发现它已经在踩 bug）。
                //
                // 插件默认跟踪**每一个**窗口，于是登录窗也被记了尺寸 —— 而它撞的正是
                // `discard_broken_window_state` 那个 Retina 物理/逻辑像素 bug。
                // 实测本机状态文件里 `loongport-login` 被存成 `960x1440`，
                // 恰好是 `.inner_size(480, 720)` 的两倍（存的是物理像素、读时按逻辑用）
                // ⇒ 每次打开都会翻倍，最终撑满屏幕。而那道清理**只判
                // `MAIN_WINDOW_LABEL`**，救不了它。
                //
                // 对登录窗而言「记住用户调过的大小」本来就没价值：那个尺寸是按登录表单
                // 的宽度定的，每次打开都该是它。所以不是「修 bug」而是**它压根不该被跟踪**。
                //
                // 用插件原生的 `with_denylist` / `with_filter` 而不是自己在保存前过滤：
                // 那是它为这件事提供的 happy path，手写过滤等于重造一遍它
                // `on_window_ready` 里的同一个判断。
                .with_denylist(&[relay::login::LOGIN_WINDOW_LABEL])
                // 站点页面窗（充值 / 查看用量）**每个中转站各一个**（label 是
                // `loongport-purchase-<id>` / `loongport-usage-<id>`），label 不是定值
                // ⇒ 只能按前缀判，用 `with_filter` 而不是 denylist。
                // 返回 false = 不保存这个窗口的状态。
                .with_filter(|label| !relay::purchase::is_site_window_label(label))
                .build(),
        )
        // ⚠️ 这道清理**必须在 window-state 插件读文件之前**跑。插件在
        // `RunEvent::Ready` 之前就恢复窗口几何，放进 `.setup()` 里已经太晚了。
        .setup(|app| {
            discard_broken_window_state(app.config());
            Ok(())
        })
        .setup(|app| {
            let _ = rustls::crypto::ring::default_provider().install_default();

            // 预先刷新 Store 覆盖配置，确保后续路径读取正确（日志/数据库等）
            app_store::refresh_app_config_dir_override(app.handle());
            panic_hook::init_app_config_dir(crate::config::get_app_config_dir())?;

            // 初始化日志（输出到 <app_config_dir>/logs/loongport.log）
            {
                use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

                let log_dir = panic_hook::get_log_dir();

                // 确保日志目录存在
                if let Err(e) = std::fs::create_dir_all(&log_dir) {
                    eprintln!("创建日志目录失败: {e}");
                }

                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        // 底层保留 Trace 能力，便于加载用户配置后动态调高级别。
                        // 插件注册后会立即把全局级别收紧到 Info，避免启动阶段全量 Trace。
                        .level(log::LevelFilter::Trace)
                        // plugin-log 的前端 command 会直达 logger，绕过 log 宏的全局
                        // max_level；在分发层补一次过滤，确保动态总开关同样约束前端日志。
                        .filter(|metadata| {
                            runtime_log_level_allows(metadata.level(), log::max_level())
                        })
                        .targets([
                            Target::new(TargetKind::Stdout),
                            Target::new(TargetKind::Folder {
                                path: log_dir,
                                file_name: Some("soloapi-connect".into()),
                            }),
                        ])
                        // KeepSome(4) 保留 4 个轮转归档，加上当前文件最多约 100 MiB。
                        // 轮转仅按大小触发；跨重启继续追加，不再丢失上一次运行的日志。
                        .rotation_strategy(RotationStrategy::KeepSome(4))
                        .max_file_size(20 * 1024 * 1024)
                        .timezone_strategy(TimezoneStrategy::UseLocal)
                        // 所有 Rust 与 WebView 日志共享同一最终安全出口：即使某个调用点
                        // 忘了主动脱敏，写入 stdout/文件前仍会统一清理凭据、URL query、
                        // 请求/响应正文并限制长度。
                        .format(|out, message, record| {
                            let timestamp = chrono::Local::now()
                                .format("%Y-%m-%d][%H:%M:%S")
                                .to_string();
                            let line = diagnostics::format_log_line(
                                &timestamp,
                                record.level(),
                                record.target(),
                                &message.to_string(),
                            );
                            out.finish(format_args!("{line}"));
                        })
                        .build(),
                )?;

                // 用户配置存在数据库中，数据库尚未打开时使用保守的 Info 级别。
                log::set_max_level(log::LevelFilter::Info);
                log::info!("=== LoongPort v{} started ===", env!("CARGO_PKG_VERSION"));
            }

            // 首次读取覆盖路径时 logger 尚未可用；此处重放一次，
            // 让 Store 损坏或路径无效等启动警告能够真正落盘。
            let _ = app_store::refresh_app_config_dir_override(app.handle());

            #[cfg(target_os = "windows")]
            set_windows_app_user_model_id(app.handle());


            // 注入 AppHandle 给 usage_events，让无 AppHandle 持有的写日志路径
            // 也能向前端推送 `usage-log-recorded`。
            // 放在日志系统初始化之后，确保 init 的日志能正常输出。
            usage_events::init(app.handle().clone());

            // 初始化数据库
            let app_config_dir = crate::config::get_app_config_dir();
            let db_path = app_config_dir.join(crate::config::DB_FILE_NAME);
            // 现在创建数据库（包含 Schema 迁移）
            //
            // 说明：从 v3.8.* 升级的用户通常会走到这里的 SQLite schema 迁移，
            // 若迁移失败（数据库损坏/权限不足/user_version 过新等），需要给用户明确提示，
            // 否则表现可能只是“应用打不开/闪退”。
            //
            // 预检：数据库版本过新时，必须先于任何 schema 写操作（create_tables 内含
            // DROP/ALTER 等 DDL）进入恢复界面，避免旧应用对读不懂的更新版 DB 落写。
            //
            // 两个版本计数器各查各的：上游的 `user_version` 和 LoongPort 自己的
            // `loongport_schema_version` 表（为什么有两套见 loongport_schema 模块文档）。
            // 后者的检查原本只在 `Database::init` 内部才有，那里已错过预检窗口。
            match crate::database::Database::stored_user_version_exceeds_supported(&db_path) {
                Ok(Some(version)) => {
                    log::warn!("数据库版本过新（v{version}），引导用户在应用内升级应用");
                    enter_db_version_too_new_recovery(
                        app.handle(),
                        &db_path,
                        format!(
                            "数据库版本过新（{version}），当前应用仅支持 {}，请升级应用后再尝试。",
                            crate::database::SCHEMA_VERSION
                        ),
                        version,
                        crate::database::SCHEMA_VERSION,
                    );
                    return Ok(());
                }
                Ok(None) => {}
                Err(e) => {
                    log::warn!("预检数据库版本失败，继续正常初始化流程: {e}");
                }
            }
            match crate::database::loongport_schema::stored_version_exceeds_supported(&db_path) {
                Ok(Some(version)) => {
                    log::warn!(
                        "LoongPort 数据版本过新（v{version}），引导用户在应用内升级应用"
                    );
                    enter_db_version_too_new_recovery(
                        app.handle(),
                        &db_path,
                        format!(
                            "LoongPort 数据版本过新（{version}），当前应用仅支持 {}，请升级应用后再尝试。",
                            crate::database::loongport_schema::LOONGPORT_SCHEMA_VERSION
                        ),
                        version,
                        crate::database::loongport_schema::LOONGPORT_SCHEMA_VERSION,
                    );
                    return Ok(());
                }
                Ok(None) => {}
                Err(e) => {
                    log::warn!("预检 LoongPort 数据版本失败，继续正常初始化流程: {e}");
                }
            }

            let coordinator = secrets::startup::StartupCoordinator::new(app_config_dir);
            app.manage(coordinator);
            secrets::startup::try_automatic_unlock(app.handle());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            soloapi::soloapi_preflight,
            soloapi::soloapi_desktop_groups,
            soloapi::soloapi_catalog,
            soloapi::soloapi_account_status,
            soloapi::soloapi_logout,
            soloapi::soloapi_check_update,
            soloapi::soloapi_install_update,
            soloapi::soloapi_take_open_intent,
            soloapi::soloapi_prepare_group,
            soloapi::soloapi_connections,
            soloapi::soloapi_open_connection,
            soloapi::soloapi_config_locations,
            soloapi::soloapi_confirm_config_location,
            soloapi::soloapi_connect_client,
            soloapi::soloapi_verify,
            soloapi::soloapi_restore,
            soloapi::soloapi_open_client,
            soloapi::soloapi_open_codex_for_detection,
            soloapi::soloapi_open_client_for_detection,
            secrets::startup::unlock_secret_vault,
            secrets::startup::preview_secret_reset,
            secrets::startup::reset_secret_vault,
            secrets::startup::preview_startup_restore,
            secrets::startup::restore_startup_vault,
            commands::relay_check_session,
            commands::relay_import_site,
            commands::relay_purchase,
            commands::relay_refresh,
            commands::relay_list_relays,
            commands::open_external,
            commands::get_init_error,
            commands::set_window_theme,
            commands::restart_app,
            commands::open_app_config_folder,
            commands::check_app_update_available,
            commands::install_update_and_restart,
        ]);

    let app = builder
        .build(tauri::generate_context!())
        .expect("error while running tauri application");

    app.run(|app_handle, event| {
        // 处理退出请求（所有平台）
        if let RunEvent::ExitRequested { api, code, .. } = &event {
            match classify_exit_request(*code) {
                // code 为 None 表示运行时自动触发（如隐藏窗口的 WebView 被回收导致无存活窗口），
                // 此时应仅阻止退出、保持托盘后台运行。
                ExitRequestAction::StayInTray => {
                    log::info!("运行时触发退出请求（无存活窗口），阻止退出以保持托盘后台运行");
                    api.prevent_exit();
                    return;
                }
                // code 为 RESTART_EXIT_CODE：app.restart() / 自更新 relaunch 发起的重启。
                // 这条路径上 prevent_exit() 会被 Tauri 忽略，事件循环必定退出，随后由
                // Tauri 在 RunEvent::Exit 后用新二进制 re-exec（macOS 会按更新后的
                // Info.plist 解析可执行名）。
                //
                // 绝不能复用下面的异步清理任务：该任务在 tokio 线程调 save_window_state，
                // 持有 window-state 插件锁的同时向主线程查询窗口几何；而主线程此刻正在
                // 退出事件循环，并在插件自带的 RunEvent::Exit 钩子里等待同一把锁——双方
                // 互等造成进程永久卡死（更新已安装但应用冻结、不再重启，见 #3998）。
                //
                // 重启路径交还 Tauri 默认流程即可：
                //   - 窗口状态：插件 Exit 钩子在主线程保存（同线程读取窗口几何，无死锁）
                //   - 托盘图标：Tauri 内部 cleanup_before_exit 清理，正常走 Drop
                //   - 代理/Live 配置：无需恢复，重启后新实例立即接管并恢复代理状态
                //   - 100ms 落盘等待：重启前的 DB 写入均为命令驱动、此刻已完成，
                //     与所有 Tauri 应用默认重启路径的行为一致，无需额外等待
                ExitRequestAction::DeferToTauriRestart => {
                    log::info!("收到重启请求 (code={code:?})，交由 Tauri 默认重启流程 re-exec");
                    return;
                }
                // 其它 Some(_)：用户主动调用 app.exit() 退出（如托盘菜单"退出"），
                // 此时执行清理后退出。
                ExitRequestAction::CleanupAndExit => {}
            }

            log::info!("收到用户主动退出请求 (code={code:?})，开始清理...");
            api.prevent_exit();

            let app_handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                save_window_state_before_exit(&app_handle);
                cleanup_before_exit(&app_handle).await;
                // 先于 std::process::exit 显式移除托盘图标。
                // 进程直接退出时 Tauri 运行时不走正常 Drop 流程，
                // 不会向 Windows Shell 发送 NIM_DELETE，导致已退出的进程
                // 注册的图标仍残留在系统托盘（鼠标悬停 Shell 才会重绘发现进程已死）。
                remove_tray_icon_before_exit(&app_handle);
                log::info!("清理完成，退出应用");

                // 短暂等待确保所有 I/O 操作（如数据库写入）刷新到磁盘
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;

                // 使用 std::process::exit 避免再次触发 ExitRequested
                std::process::exit(0);
            });
            return;
        }

        #[cfg(target_os = "macos")]
        {
            match event {
                // macOS 在 Dock 图标被点击并重新激活应用时会触发 Reopen 事件，这里手动恢复主窗口
                RunEvent::Reopen { .. } => {
                    if let Some(window) = app_handle.get_webview_window("main") {
                        #[cfg(target_os = "windows")]
                        {
                            let _ = window.set_skip_taskbar(false);
                        }
                        let _ = window.unminimize();
                        let _ = window.show();
                        let _ = window.set_focus();
                        tray::apply_tray_policy(app_handle, true);
                    } else if crate::lightweight::is_lightweight_mode() {
                        if let Err(e) = crate::lightweight::exit_lightweight_mode(app_handle) {
                            log::error!("退出轻量模式重建窗口失败: {e}");
                        }
                    }
                }
                // 处理通过自定义 URL 协议触发的打开事件（例如 ccswitch://...）
                RunEvent::Opened { urls } => {
                    if let Some(url) = urls.first() {
                        let url_str = url.to_string();
                        log::info!(
                            "RunEvent::Opened with URL: {}",
                            url_for_log(&url_str)
                        );

                        if url_str
                            .starts_with(&format!("{}://", crate::deeplink::APP_SCHEME))
                        {
                            if crate::lightweight::is_lightweight_mode() {
                                if let Err(e) = crate::lightweight::exit_lightweight_mode(app_handle)
                                {
                                    log::error!("退出轻量模式重建窗口失败: {e}");
                                }
                            }

                            // 解析并广播深链接事件，复用与 single_instance 相同的逻辑
                            match crate::deeplink::parse_deeplink_url(&url_str) {
                                Ok(request) => {
                                    log::info!(
                                        "Successfully parsed deep link from RunEvent::Opened: resource={}, app={:?}",
                                        request.resource,
                                        request.app
                                    );

                                    if let Err(e) =
                                        app_handle.emit(crate::events::DEEPLINK_IMPORT, &request)
                                    {
                                        log::error!(
                                            "Failed to emit deep link event from RunEvent::Opened: {e}"
                                        );
                                    }
                                }
                                Err(e) => {
                                    log::error!(
                                        "Failed to parse deep link URL from RunEvent::Opened: {e}"
                                    );

                                    if let Err(emit_err) = app_handle.emit(
                                        "deeplink-error",
                                        serde_json::json!({
                                            "url": url_str,
                                            "error": e.to_string()
                                        }),
                                    ) {
                                        log::error!(
                                            "Failed to emit deep link error event from RunEvent::Opened: {emit_err}"
                                        );
                                    }
                                }
                            }

                            // 确保主窗口可见
                            if let Some(window) = app_handle.get_webview_window("main") {
                                let _ = window.unminimize();
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        #[cfg(not(target_os = "macos"))]
        {
            let _ = (app_handle, event);
        }
    });
}

// ============================================================
// 应用退出清理
// ============================================================

#[cfg(feature = "gui")]
/// 应用退出前的清理工作
///
/// 在应用退出前检查代理服务器状态，如果正在运行则停止代理并恢复 Live 配置。
/// 确保 Claude Code/Codex/Gemini 的配置不会处于损坏状态。
/// 使用 stop_with_restore_keep_state 保留 settings 表中的代理状态，下次启动时自动恢复。
pub async fn cleanup_before_exit(app_handle: &tauri::AppHandle) {
    if let Some(state) = app_handle.try_state::<store::AppState>() {
        let proxy_service = &state.proxy_service;

        // 退出时也需要兜底：代理可能已崩溃/未运行，但 Live 接管残留仍在（占位符/备份）。
        let has_backups = match state.db.has_any_live_backup().await {
            Ok(v) => v,
            Err(e) => {
                log::error!("退出时检查 Live 备份失败: {e}");
                false
            }
        };
        let live_taken_over = proxy_service.detect_takeover_in_live_configs();
        let needs_restore = has_backups || live_taken_over;

        if needs_restore {
            log::info!("检测到接管残留，开始恢复 Live 配置（保留代理状态）...");
            // 使用 keep_state 版本，保留 settings 表中的代理状态
            if let Err(e) = proxy_service.stop_with_restore_keep_state().await {
                log::error!("退出时恢复 Live 配置失败: {e}");
            } else {
                log::info!("已恢复 Live 配置（代理状态已保留，下次启动将自动恢复）");
            }
            return;
        }

        // 非接管模式：代理在运行则仅停止代理
        if proxy_service.is_running().await {
            log::info!("检测到代理服务器正在运行，开始停止...");
            if let Err(e) = proxy_service.stop().await {
                log::error!("退出时停止代理失败: {e}");
            }
            log::info!("代理服务器清理完成");
        }
    }
}

/// 主动从系统托盘移除托盘图标。
///
/// `std::process::exit` 会绕过 Tauri 运行时，触发不了 `TrayIcon::drop()`，
/// 也就不会向 Windows Shell 发 `NIM_DELETE`。结果是进程退出后托盘里
/// 仍保留一个死图标的缓存占位（Shell 不会主动重绘，需要鼠标悬停才刷新）。
///
/// 通过 `set_visible(false)` 走 `WM_USER_HIDE_TRAYICON` 消息路径，
/// 触发 tray-icon 内部的 `remove_tray_icon` → `Shell_NotifyIconW(NIM_DELETE)`，
/// 在进程结束前干净地把图标摘掉。其它平台 `set_visible(false)` 也是
/// 正常的隐藏/移除语义，作为跨平台兜底也安全。
#[cfg(feature = "gui")]
pub(crate) fn remove_tray_icon_before_exit(app_handle: &tauri::AppHandle) {
    if let Some(tray) = app_handle.tray_by_id(tray::TRAY_ID) {
        if let Err(e) = tray.set_visible(false) {
            log::warn!("退出时移除托盘图标失败: {e}");
        } else {
            log::info!("已显式从系统托盘移除图标");
        }
    }
}

// ============================================================
// 启动时恢复代理状态
// ============================================================

#[cfg(feature = "gui")]
#[cfg(feature = "gui")]
/// 进入「数据库版本过新（应用过旧）」恢复模式。
///
/// 记下 init error（前端 `main.tsx` 据 `kind = "db_version_too_new"` 渲染应用内
/// 升级恢复界面而非正常 App），并强制显示主窗口（它默认 `visible: false`）。
/// 上游 `user_version` 与 LoongPort 自己的版本表两个计数器共用这一个入口。
fn enter_db_version_too_new_recovery(
    app: &tauri::AppHandle,
    db_path: &std::path::Path,
    error: String,
    db_version: i32,
    supported_version: i32,
) {
    crate::init_status::set_init_error(crate::init_status::InitErrorPayload {
        path: db_path.display().to_string(),
        error,
        kind: Some("db_version_too_new".to_string()),
        db_version: Some(db_version),
        supported_version: Some(supported_version),
    });
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

// ============================================================
// 退出请求分类
// ============================================================

#[cfg(feature = "gui")]
/// `RunEvent::ExitRequested` 的三类来源，处理方式必须区分。
///
/// 关键约束：重启请求（`code == RESTART_EXIT_CODE`）上 `prevent_exit()` 会被
/// Tauri 静默忽略（见 `ExitRequestApi::prevent_exit` 文档），事件循环必定继续
/// 退出并触发各插件的 `RunEvent::Exit` 钩子；任何与之并发的自定义清理任务都
/// 可能与插件退出钩子争用同一状态而死锁。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExitRequestAction {
    /// `code` 为 `None`：运行时自动触发（如隐藏窗口的 WebView 被回收导致无存活
    /// 窗口），阻止退出、保持托盘后台运行。
    StayInTray,
    /// `code` 为 `RESTART_EXIT_CODE`：`app.restart()` / 自更新 relaunch 发起的
    /// 重启，不拦截、不做自定义清理，交还 Tauri 默认 re-exec 流程。
    DeferToTauriRestart,
    /// 其它 `Some(_)`：用户主动退出（托盘「退出」等），执行完整异步清理后结束进程。
    CleanupAndExit,
}

#[cfg(feature = "gui")]
fn classify_exit_request(code: Option<i32>) -> ExitRequestAction {
    match code {
        None => ExitRequestAction::StayInTray,
        Some(tauri::RESTART_EXIT_CODE) => ExitRequestAction::DeferToTauriRestart,
        Some(_) => ExitRequestAction::CleanupAndExit,
    }
}

// ============================================================
// 在应用主动退出前显式持久化窗口状态
// ============================================================

#[cfg(feature = "gui")]
/// 启动前丢弃**明显坏掉**的窗口状态。
///
/// ## 为什么需要这道防护（2026-08-02 实测踩过）
///
/// `tauri-plugin-window-state` 在 Retina 上**存物理像素、读时按物理像素用** ——
/// 于是每次启动窗口都变成上次的一半：1000 → 500 → 250 → 125 → 62 → 15 …
/// 最后小到看不见、且位置漂到屏幕外（实测存到过 `15x10 @ (-28,33)`）。
/// 用户看到的现象是**「app 打开了但找不到窗口」**，而日志一切正常
/// （`主窗口已显示`），进程也在跑 —— 极难排查。
///
/// 判据只用 `minWidth` / `minHeight`：那是 `tauri.conf.json` 里声明的「窗口不该
/// 小于这个」，比任何我们自己编的阈值都可靠。低于它就是坏值 ⇒ 删掉状态文件，
/// 让插件回落到 `tauri.conf.json` 的默认尺寸。
///
/// **只在明显坏时才动**：正常尺寸（含用户自己调小到接近下限的）一律不碰 ——
/// 记住窗口位置是这个插件的全部价值。
fn discard_broken_window_state(app_config: &tauri::Config) {
    let Some(window) = app_config.app.windows.first() else {
        return;
    };
    // 这两个在 tauri.conf.json 里都声明了；没声明时不做判断（无从判断）。
    let (Some(min_w), Some(min_h)) = (window.min_width, window.min_height) else {
        return;
    };

    let Some(dir) = dirs::data_dir().map(|d| d.join(&app_config.identifier)) else {
        return;
    };
    let state_file = dir.join(".window-state.json");
    let Ok(text) = std::fs::read_to_string(&state_file) else {
        return; // 首次启动没有这个文件，正常。
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
        // 文件坏了也删 —— 插件读不动它反而会静默用默认值，删掉更干净。
        let _ = std::fs::remove_file(&state_file);
        return;
    };

    let too_small = json
        .get(MAIN_WINDOW_LABEL)
        .and_then(|m| {
            let w = m.get("width")?.as_f64()?;
            let h = m.get("height")?.as_f64()?;
            Some(w < min_w || h < min_h)
        })
        .unwrap_or(false);

    if too_small {
        log::warn!(
            "窗口状态小于 tauri.conf.json 声明的下限（{min_w}x{min_h}），已丢弃并回落到默认尺寸"
        );
        let _ = std::fs::remove_file(&state_file);
    }
}

#[cfg(feature = "gui")]
fn window_state_flags() -> StateFlags {
    StateFlags::POSITION | StateFlags::SIZE | StateFlags::MAXIMIZED
}

#[cfg(feature = "gui")]
/// 当前应用的退出路径会拦截 `ExitRequested` 并最终直接 `std::process::exit(0)`，
/// 这里需要在真正结束进程前手动落盘，避免 window-state 插件的默认退出钩子被绕过。
pub fn save_window_state_before_exit(app_handle: &tauri::AppHandle) {
    if let Err(err) = app_handle.save_window_state(window_state_flags()) {
        log::error!("退出前保存窗口状态失败: {err}");
    } else {
        log::info!("已在退出前保存窗口状态");
    }
}

#[cfg(feature = "gui")]
/// 主动释放 single-instance 锁。
///
/// macOS single-instance 使用 `/tmp/{identifier}.sock`。我们有若干路径会直接
/// `std::process::exit(0)`，不会触发插件挂在 `RunEvent::Exit` 上的清理钩子。
/// 重启前主动 destroy 可以避免新进程误连旧 listener 后自行退出。
pub fn destroy_single_instance_lock(app_handle: &tauri::AppHandle) {
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    tauri_plugin_single_instance::destroy(app_handle);
}

#[cfg(feature = "gui")]
/// 清理托盘图标、释放 single-instance 锁后重启当前应用。
///
/// 直接走 `tauri::process::restart`（spawn 新进程 + `exit(0)`），不经过事件
/// 循环退出，因此 Tauri 内部的 `cleanup_before_exit` 和各插件的
/// `RunEvent::Exit` 钩子都不会执行。需要的清理由调用方与本函数显式补偿：
/// 窗口状态、代理/Live 恢复（调用方）；托盘图标、single-instance 锁（本函数）。
///
/// 有意不调 `AppHandle::cleanup_before_exit()`：它会在调用线程上 Drop 托盘
/// 图标，而 macOS 的 NSStatusItem 操作要求主线程；`set_visible(false)` 走
/// `run_item_main_thread` 代理，跨线程安全（见 `remove_tray_icon_before_exit`）。
pub fn restart_process(app_handle: &tauri::AppHandle) -> ! {
    remove_tray_icon_before_exit(app_handle);
    destroy_single_instance_lock(app_handle);
    tauri::process::restart(&app_handle.env());
}

#[cfg(all(test, feature = "gui"))]
mod tests {
    use super::{
        classify_exit_request, redact_url_for_log, redact_url_for_log_with_secrets,
        redact_url_origin_for_log, runtime_log_level_allows, ExitRequestAction,
    };

    #[test]
    fn log_url_redaction_strips_credentials_and_query_keeps_path() {
        // userinfo 与整个 query 剥离，path 保留用于诊断 base_url 配错。
        assert_eq!(
            redact_url_for_log(
                "https://user:secret@example.com:8443/v1/models?key=top-secret&alt=sse"
            ),
            "https://example.com:8443/v1/models"
        );
        // scheme-relative 保持形态，userinfo 去掉。
        assert_eq!(
            redact_url_for_log("//user:sk-secret@gw.example.com/v1"),
            "//gw.example.com/v1"
        );
        // 无 scheme 的裸 userinfo。
        assert_eq!(
            redact_url_for_log("user:sk-secret@gw.example.com/v1"),
            "gw.example.com/v1"
        );
        // 无法解析为绝对 URL 时：丢 query，其余原样保留。
        assert_eq!(redact_url_for_log("not-a-url?token=secret"), "not-a-url");
        // 不再对 path 段做“看起来像密钥”的形状猜测，正常路径完整保留。
        assert_eq!(
            redact_url_for_log("https://host.example/v1/models/gemini-2.5-pro"),
            "https://host.example/v1/models/gemini-2.5-pro"
        );
    }

    #[test]
    fn log_url_redaction_replaces_known_secret_values() {
        // 精确匹配已知密钥值：无论它出现在 path 还是别处都被抹掉。
        let secrets = vec!["k-9f3a7c2b1e".to_string()];
        assert_eq!(
            redact_url_for_log_with_secrets("https://gw.example.com/k-9f3a7c2b1e/v1", &secrets),
            "https://gw.example.com/[REDACTED]/v1"
        );
        // 过短(<8)的已知值不参与子串脱敏，避免误伤 /v1/ 之类的正常路径。
        let short_secrets = vec!["api".to_string()];
        assert_eq!(
            redact_url_for_log_with_secrets("https://api.example.com/v1", &short_secrets),
            "https://api.example.com/v1"
        );
    }

    #[test]
    fn log_url_origin_drops_path_for_credential_in_path() {
        // 没有已知密钥可脱敏时，凭据可能整个内嵌在 path，只记 origin。
        assert_eq!(
            redact_url_origin_for_log("https://gw.example.com/k-9f3a7c2b1e/v1"),
            "https://gw.example.com"
        );
        assert_eq!(
            redact_url_origin_for_log("https://user:pass@gw.example.com:8443/secret/v1"),
            "https://gw.example.com:8443"
        );
        assert_eq!(
            redact_url_origin_for_log("//gw.example.com/secret/v1"),
            "//gw.example.com"
        );
    }

    #[test]
    fn runtime_log_filter_honors_dynamic_max_level() {
        assert!(!runtime_log_level_allows(
            log::Level::Error,
            log::LevelFilter::Off
        ));
        assert!(runtime_log_level_allows(
            log::Level::Error,
            log::LevelFilter::Info
        ));
        assert!(runtime_log_level_allows(
            log::Level::Info,
            log::LevelFilter::Info
        ));
        assert!(!runtime_log_level_allows(
            log::Level::Debug,
            log::LevelFilter::Info
        ));
    }

    #[test]
    fn no_code_keeps_app_alive_in_tray() {
        assert_eq!(classify_exit_request(None), ExitRequestAction::StayInTray);
    }

    #[test]
    fn restart_exit_code_defers_to_tauri_default_restart() {
        assert_eq!(
            classify_exit_request(Some(tauri::RESTART_EXIT_CODE)),
            ExitRequestAction::DeferToTauriRestart
        );
    }

    #[test]
    fn user_exit_codes_run_cleanup_then_exit() {
        assert_eq!(
            classify_exit_request(Some(0)),
            ExitRequestAction::CleanupAndExit
        );
        assert_eq!(
            classify_exit_request(Some(1)),
            ExitRequestAction::CleanupAndExit
        );
    }
}
