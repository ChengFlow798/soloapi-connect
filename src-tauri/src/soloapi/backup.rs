//! Encrypted first-use backups. Restore destinations are recomputed, never trusted from disk.
use crate::{app_config::AppType, error::AppError, secrets::files::OwnedFile, SecretSession};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{path::PathBuf, sync::Mutex};

static LOCK: Mutex<()> = Mutex::new(());
const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Snapshot {
    path: PathBuf,
    content: Option<Vec<u8>>,
}

fn locations(app: &AppType) -> Result<Vec<PathBuf>, AppError> {
    super::paths::current_files(app).map_err(AppError::Config)
}

fn original_at(app: &AppType, paths: &[PathBuf]) -> Result<OwnedFile, AppError> {
    let identities: Vec<_> = paths
        .iter()
        .map(|path| super::paths::display(path))
        .collect();
    let digest = Sha256::digest(
        serde_json::to_vec(&identities).map_err(|source| AppError::JsonSerialize { source })?,
    );
    let key = u128::from_be_bytes(digest[..16].try_into().expect("sha256 prefix"));
    let id = match app {
        AppType::Codex => 1,
        AppType::Claude => 2,
        AppType::ClaudeDesktop => 3,
        _ => return Err(AppError::Config("不支持此备份类型".into())),
    };
    OwnedFile::registered(format!("backups/soloapi/original_{id}_{key}.json"))
}

fn original(app: &AppType) -> Result<OwnedFile, AppError> {
    let id = match app {
        AppType::Codex => 1,
        AppType::Claude => 2,
        AppType::ClaudeDesktop => 3,
        _ => return Err(AppError::Config("不支持此备份类型".into())),
    };
    OwnedFile::registered(format!("backups/soloapi/original_{id}.json"))
}

fn capture(paths: &[PathBuf]) -> Result<Vec<Snapshot>, AppError> {
    paths
        .iter()
        .map(|path| {
            let content = match std::fs::metadata(path) {
                Ok(meta) if meta.is_file() && meta.len() <= MAX_FILE_BYTES => {
                    Some(std::fs::read(path).map_err(|e| AppError::io(path, e))?)
                }
                Ok(_) => {
                    return Err(AppError::Config(
                        "配置文件异常或超过 32 MB，已停止写入".into(),
                    ))
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(AppError::io(path, e)),
            };
            Ok(Snapshot {
                path: path.clone(),
                content,
            })
        })
        .collect()
}

fn save_original(
    session: &SecretSession,
    file: &OwnedFile,
    paths: &[PathBuf],
) -> Result<(), AppError> {
    if file.path(session).exists() {
        // A damaged existing backup must not be silently overwritten.
        let saved: Vec<Snapshot> = serde_json::from_slice(&file.read(session)?)
            .map_err(|_| AppError::Config("备份格式异常，配置未改动".into()))?;
        validate_paths(&saved, paths)?;
        return Ok(());
    }
    file.write(
        session,
        &serde_json::to_vec(&capture(paths)?)
            .map_err(|source| AppError::JsonSerialize { source })?,
    )
}

pub(crate) fn before_write(session: &SecretSession, app: &AppType) -> Result<(), AppError> {
    if !matches!(
        app,
        AppType::Codex | AppType::Claude | AppType::ClaudeDesktop
    ) {
        return Ok(());
    }
    super::paths::guard_write(app)?;
    let paths = locations(app)?;
    if paths.is_empty() {
        return Ok(());
    }
    let _guard = LOCK
        .lock()
        .map_err(|_| AppError::Config("备份锁不可用，请重启接入助手".into()))?;
    let file = original_at(app, &paths)?;
    let legacy = original(app)?;
    if !file.path(session).exists() && legacy.path(session).exists() {
        let mut saved: Vec<Snapshot> = serde_json::from_slice(&legacy.read(session)?)
            .map_err(|_| AppError::Config("原备份损坏，已停止写入，请联系支持".into()))?;
        if validate_paths(&saved, &paths).is_ok() {
            for (snapshot, path) in saved.iter_mut().zip(&paths) {
                snapshot.path = path.clone();
            }
            file.write(
                session,
                &serde_json::to_vec(&saved).map_err(|source| AppError::JsonSerialize { source })?,
            )?;
        }
    }
    save_original(session, &file, &paths)
}

fn validate_paths(saved: &[Snapshot], expected: &[PathBuf]) -> Result<(), AppError> {
    if saved.len() != expected.len()
        || saved.iter().zip(expected).any(|(snapshot, path)| {
            super::paths::display(&snapshot.path) != super::paths::display(path)
        })
    {
        return Err(AppError::Config(
            "配置路径已改变，不能将旧备份写到新的位置。请联系支持核对路径。".into(),
        ));
    }
    Ok(())
}

fn apply(saved: &[Snapshot]) -> Result<(), AppError> {
    for snapshot in saved {
        match &snapshot.content {
            Some(bytes) => {
                if let Some(parent) = snapshot.path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| AppError::io(parent, e))?;
                }
                crate::config::atomic_write_private(&snapshot.path, bytes)?;
            }
            None => match std::fs::remove_file(&snapshot.path) {
                Ok(()) => (),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(e) => return Err(AppError::io(&snapshot.path, e)),
            },
        }
    }
    Ok(())
}

pub(crate) fn restore(session: &SecretSession, app: &AppType) -> Result<(), AppError> {
    let _guard = LOCK
        .lock()
        .map_err(|_| AppError::Config("备份锁不可用".into()))?;
    let paths = locations(app)?;
    let scoped = original_at(app, &paths)?;
    let file = if scoped.path(session).exists() {
        scoped
    } else {
        original(app)?
    };
    if !file.path(session).exists() {
        return Err(AppError::Config(
            "这个配置位置尚无接入备份；不会改动任何配置".into(),
        ));
    }
    let mut saved: Vec<Snapshot> = serde_json::from_slice(&file.read(session)?)
        .map_err(|_| AppError::Config("备份格式异常，配置未改动".into()))?;
    validate_paths(&saved, &paths)?;
    for (snapshot, path) in saved.iter_mut().zip(&paths) {
        snapshot.path = path.clone();
    }
    let current = capture(&paths)?;
    let recovery = OwnedFile::registered(format!(
        "backups/soloapi/recovery_{}.json",
        chrono::Utc::now().timestamp_millis()
    ))?;
    recovery.write(
        session,
        &serde_json::to_vec(&current).map_err(|source| AppError::JsonSerialize { source })?,
    )?;
    super::ensure_closed(app)?;
    if let Err(error) = apply(&saved) {
        apply(&current).map_err(|_| {
            AppError::Config(
                "恢复和回滚均未完成。当前配置已加密留存，请联系支持，暂勿启动目标软件。".into(),
            )
        })?;
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backups_for_different_locations_do_not_collide() {
        let temp = tempfile::tempdir().unwrap();
        let session = SecretSession::from_context(
            temp.path().join("vault"),
            crate::secrets::VaultContext::generate().unwrap(),
        );
        let a = vec![temp.path().join("a/config.toml")];
        let b = vec![temp.path().join("b/config.toml")];
        std::fs::create_dir_all(a[0].parent().unwrap()).unwrap();
        std::fs::create_dir_all(b[0].parent().unwrap()).unwrap();
        std::fs::write(&a[0], b"first").unwrap();
        std::fs::write(&b[0], b"second").unwrap();
        let af = original_at(&AppType::Codex, &a).unwrap();
        let bf = original_at(&AppType::Codex, &b).unwrap();
        assert_ne!(af.path(&session), bf.path(&session));
        save_original(&session, &af, &a).unwrap();
        save_original(&session, &bf, &b).unwrap();
        let saved: Vec<Snapshot> = serde_json::from_slice(&af.read(&session).unwrap()).unwrap();
        assert!(validate_paths(&saved, &b).is_err());
        assert_eq!(saved[0].content.as_deref(), Some(&b"first"[..]));
    }
    #[test]
    fn first_backup_is_encrypted_immutable_and_restores_absent_files() {
        let dir = tempfile::tempdir().unwrap();
        let session = SecretSession::from_context(
            dir.path().join("vault"),
            crate::secrets::VaultContext::generate().unwrap(),
        );
        let paths = vec![
            dir.path().join("settings.json"),
            dir.path().join("new-config.json"),
        ];
        std::fs::write(&paths[0], b"original-secret-canary").unwrap();
        let file = original(&AppType::Claude).unwrap();
        save_original(&session, &file, &paths).unwrap();
        assert!(
            !String::from_utf8_lossy(&std::fs::read(file.path(&session)).unwrap())
                .contains("original-secret-canary")
        );
        std::fs::write(&paths[0], b"changed").unwrap();
        std::fs::write(&paths[1], b"created").unwrap();
        save_original(&session, &file, &paths).unwrap();
        let saved: Vec<Snapshot> = serde_json::from_slice(&file.read(&session).unwrap()).unwrap();
        validate_paths(&saved, &paths).unwrap();
        apply(&saved).unwrap();
        assert_eq!(std::fs::read(&paths[0]).unwrap(), b"original-secret-canary");
        assert!(!paths[1].exists());
        assert!(validate_paths(&saved, &[dir.path().join("unrelated")]).is_err());
        std::fs::write(file.path(&session), b"corrupt").unwrap();
        assert!(save_original(&session, &file, &paths).is_err());
        assert_eq!(std::fs::read(file.path(&session)).unwrap(), b"corrupt");
    }
}
