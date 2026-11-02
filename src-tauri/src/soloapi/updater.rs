//! Explicit, signed application updates. Checking never downloads or installs.
use crate::services::app_update::{AppUpdateCheckResult, AppUpdateInfo};
use std::time::Duration;
use tauri::Emitter;
use tauri_plugin_updater::{Update, UpdaterExt};

static INSTALL_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn validate_download_url(url: &tauri::Url) -> Result<(), String> {
    if url.scheme() != "https"
        || url.host_str() != Some("susuantoken.com")
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.path().starts_with("/downloads/connect/")
        || !url.path().ends_with(".exe")
    {
        return Err("更新包地址不属于速算通官方更新目录，已停止更新".into());
    }
    Ok(())
}

fn ensure_selected_version(expected: &str, offered: &str) -> Result<(), String> {
    if expected.is_empty() || expected != offered {
        Err("可用版本已变化，请重新检查并确认更新".into())
    } else {
        Ok(())
    }
}

async fn offered<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<Option<Update>, String> {
    // Use only this build's configured feed and public key, never old upstream
    // beta preferences or frontend-supplied URLs/keys.
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|_| "更新配置不可用，请联系支持")?;
    let update = updater
        .check()
        .await
        .map_err(|_| "暂时无法检查更新，请检查网络后重试")?;
    if let Some(update) = &update {
        validate_download_url(&update.download_url)?;
    }
    Ok(update)
}

#[tauri::command]
pub async fn soloapi_check_update(app: tauri::AppHandle) -> Result<AppUpdateCheckResult, String> {
    match offered(&app).await? {
        None => Ok(AppUpdateCheckResult::UpToDate),
        Some(update) => Ok(AppUpdateCheckResult::Available {
            info: AppUpdateInfo {
                current_version: update.current_version,
                available_version: update.version,
                notes: update.body,
                pub_date: update
                    .raw_json
                    .get("pub_date")
                    .and_then(|v| v.as_str())
                    .map(str::to_owned),
            },
        }),
    }
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    version: String,
    downloaded: u64,
    total: Option<u64>,
    phase: &'static str,
}

#[tauri::command]
pub async fn soloapi_install_update(
    app: tauri::AppHandle,
    expected_version: String,
) -> Result<(), String> {
    let _install = INSTALL_LOCK
        .try_lock()
        .map_err(|_| "更新已经开始，请稍候")?;
    let _configuration = super::paths::ACTION_LOCK
        .try_lock()
        .map_err(|_| "正在配置或恢复客户端，请完成后再更新助手")?;
    let update = offered(&app)
        .await?
        .ok_or("该更新已撤回或当前已是最新版本，请重新检查")?;
    ensure_selected_version(&expected_version, &update.version)?;
    let emit_app = app.clone();
    let version = update.version.clone();
    let mut downloaded = 0u64;
    let bytes = tokio::time::timeout(
        Duration::from_secs(300),
        update.download(
            move |chunk, total| {
                downloaded = downloaded.saturating_add(chunk as u64);
                let _ = emit_app.emit(
                    "soloapi-update-progress",
                    Progress {
                        version: version.clone(),
                        downloaded,
                        total,
                        phase: "downloading",
                    },
                );
            },
            || {},
        ),
    )
    .await
    .map_err(|_| "更新下载超时，未执行安装，请重试")?
    .map_err(|_| "更新包下载或签名验证失败，未执行安装，请重试")?;
    // The updater validates the package signature before returning any bytes.
    let _ = app.emit(
        "soloapi-update-progress",
        Progress {
            version: update.version.clone(),
            downloaded: bytes.len() as u64,
            total: Some(bytes.len() as u64),
            phase: "installing",
        },
    );
    crate::services::app_update::install_bytes_and_restart(&app, update, bytes).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "Reads the published public update feed and downloads its signed installer; never installs"]
    async fn soloapi_update_published_feed_download_and_signature() {
        use sha2::{Digest, Sha256};
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        let mut context = tauri::test::mock_context(tauri::test::noop_assets());
        context
            .config_mut()
            .plugins
            .0
            .insert("updater".into(), config["plugins"]["updater"].clone());
        context.package_info_mut().version = "0.2.4-rc.1".parse().unwrap();
        let app = tauri::test::mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)
            .unwrap();
        let update = offered(app.handle())
            .await
            .unwrap()
            .expect("published upgrade for bootstrap");
        assert_eq!(update.version, "0.2.4-rc.2");
        let bytes =
            tokio::time::timeout(Duration::from_secs(120), update.download(|_, _| {}, || {}))
                .await
                .unwrap()
                .unwrap();
        let expected = std::env::var("SOLOAPI_EXPECTED_UPDATE_SHA256")
            .expect("expected reviewed package digest");
        assert_eq!(hex::encode(Sha256::digest(&bytes)), expected);
        let key = config["plugins"]["updater"]["pubkey"].as_str().unwrap();
        crate::services::app_update::verify_installer_signature(&bytes, &update.signature, key)
            .unwrap();
        let mut corrupted = bytes;
        corrupted[0] ^= 1;
        assert!(crate::services::app_update::verify_installer_signature(
            &corrupted,
            &update.signature,
            key
        )
        .is_err());
    }
    #[test]
    fn soloapi_update_accepts_only_owned_https_installers() {
        assert!(validate_download_url(
            &tauri::Url::parse(
                "https://susuantoken.com/downloads/connect/releases/0.2.4/SusuanToken.exe"
            )
            .unwrap()
        )
        .is_ok());
        for raw in [
            "http://susuantoken.com/downloads/connect/a.exe",
            "https://susuantoken.com.evil.test/downloads/connect/a.exe",
            "https://user:secret@susuantoken.com/downloads/connect/a.exe",
            "https://susuantoken.com:8443/downloads/connect/a.exe",
            "https://susuantoken.com/downloads/connect/../other.exe",
            "https://susuantoken.com/downloads/connect/a.exe?token=secret",
            "https://susuantoken.com/downloads/connect/a.zip",
        ] {
            assert!(
                validate_download_url(&tauri::Url::parse(raw).unwrap()).is_err(),
                "{raw}"
            );
        }
    }
    #[test]
    fn soloapi_update_never_silently_installs_a_different_version() {
        assert!(ensure_selected_version("0.2.4-rc.2", "0.2.4-rc.2").is_ok());
        assert!(ensure_selected_version("0.2.4-rc.2", "0.2.5").is_err());
        assert!(ensure_selected_version("", "0.2.5").is_err());
    }
}
