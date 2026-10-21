//! Explicit, path-bound configuration selection. Discovery reads metadata only.
use crate::{app_config::AppType, error::AppError};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::{Component, Path, PathBuf},
    sync::{LazyLock, Mutex},
};

pub(super) static ACTION_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static CONFIRMED: LazyLock<Mutex<HashMap<String, Confirmation>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Clone)]
struct Confirmation {
    directories: Vec<PathBuf>,
    files: Vec<PathBuf>,
    environment: Vec<(String, String)>,
    automatic: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationFile {
    pub path: String,
    pub exists: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationChoice {
    pub directories: Vec<String>,
    pub files: Vec<LocationFile>,
    pub source: String,
    pub needs_client_check: bool,
    pub automatic: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Locations {
    pub choices: Vec<LocationChoice>,
    pub recommended: Option<usize>,
    pub notice: String,
    pub automatic_scan: bool,
}

pub(crate) fn kind(app: &str) -> Result<AppType, String> {
    match app {
        "codex" => Ok(AppType::Codex),
        "claude" => Ok(AppType::Claude),
        "claude-desktop" => Ok(AppType::ClaudeDesktop),
        _ => Err("不支持此客户端".into()),
    }
}

pub(crate) fn canonical_path(path: &Path) -> Result<PathBuf, String> {
    #[cfg(windows)]
    if matches!(path.components().next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), std::path::Prefix::UNC(..) | std::path::Prefix::VerbatimUNC(..)))
    {
        return Err("当前流程只支持 Windows 本地配置；WSL 或远程目录需在对应环境中配置。".into());
    }
    if !path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("请选择完整的绝对路径，不要使用相对路径或 ..".into());
    }
    match std::fs::symlink_metadata(path) {
        Ok(_) => {
            let resolved = std::fs::canonicalize(path)
                .map_err(|_| format!("无法访问路径：{}", path.display()))?;
            #[cfg(windows)]
            if matches!(resolved.components().next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), std::path::Prefix::UNC(..) | std::path::Prefix::VerbatimUNC(..)))
            {
                return Err("此目录指向远程位置，当前 Windows 接入流程无法核实对应客户端。".into());
            }
            Ok(resolved)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let parent = path.parent().ok_or("路径没有有效的父目录")?;
            let name = path.file_name().ok_or("路径没有有效名称")?;
            Ok(canonical_path(parent)?.join(name))
        }
        Err(_) => Err(format!("无法读取路径权限：{}", path.display())),
    }
}

pub(super) fn display(path: &Path) -> String {
    let text = path.to_string_lossy();
    if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{unc}");
    }
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
}

fn environment(app: &AppType) -> Result<Vec<(String, String)>, String> {
    if std::env::var_os("CC_SWITCH_TEST_HOME").is_some() {
        return Ok(vec![]);
    }
    let names: &[&str] = match app {
        AppType::Codex => &["CODEX_HOME"],
        AppType::ClaudeDesktop => &["LOCALAPPDATA", "APPDATA", "CLAUDE_USER_DATA_DIR"],
        _ => &["CLAUDE_CONFIG_DIR"],
    };
    let mut result = Vec::new();
    for name in names {
        if let Ok(value) = std::env::var(name) {
            if !value.trim().is_empty() {
                result.push((format!("当前进程 {name}"), value.trim().to_owned()));
            }
        }
        #[cfg(windows)]
        {
            // Only these two fixed variable names are inserted; no user-controlled shell text.
            let script = format!(
                r#"$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); @([Environment]::GetEnvironmentVariable('{name}','User'),[Environment]::GetEnvironmentVariable('{name}','Machine')) | ForEach-Object {{ if ($_ ) {{ [Environment]::ExpandEnvironmentVariables($_) }} else {{ '' }} }} | ConvertTo-Json -Compress"#
            );
            let values: Vec<String> = serde_json::from_str(&super::powershell(&script)?)
                .map_err(|_| "无法读取客户端目录环境变量，请重新检测")?;
            for (scope, value) in ["用户环境", "系统环境"].into_iter().zip(values) {
                if !value.trim().is_empty() {
                    result.push((format!("{scope} {name}"), value.trim().to_owned()));
                }
            }
        }
        for (_, value) in &result {
            if !Path::new(value).is_absolute() {
                return Err(format!("{name} 不是有效的绝对目录，请先核对客户端启动配置"));
            }
        }
    }
    Ok(result)
}

pub(super) fn files_in(app: &AppType, directories: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let files = match app {
        AppType::Codex if directories.len() == 1 => vec![
            directories[0].join("config.toml"),
            directories[0].join("auth.json"),
            directories[0].join(
                crate::codex_config::get_codex_model_catalog_path()
                    .file_name()
                    .ok_or("缺少模型目录名")?,
            ),
        ],
        AppType::Claude if directories.len() == 1 => vec![directories[0].join("settings.json")],
        AppType::ClaudeDesktop if directories.len() == 2 && directories[0] != directories[1] => {
            crate::claude_desktop_config::soloapi_paths_in(
                directories[0].clone(),
                directories[1].clone(),
            )
        }
        _ => return Err("配置目录数量或类型不正确；Desktop 与 Code 不能共用同一配置".into()),
    };
    files.iter().map(|p| {
        if std::fs::symlink_metadata(p).is_ok_and(|meta|meta.file_type().is_symlink()) {
            return Err("配置文件本身是符号链接，已停止操作以免替换链接。请联系支持核对实际文件；目录联接可以正常识别。".into());
        }
        canonical_path(p)
    }).collect()
}

fn choice(
    app: &AppType,
    dirs: Vec<PathBuf>,
    source: &str,
    check: bool,
) -> Result<LocationChoice, String> {
    let declared_dirs = dirs.clone();
    let dirs: Vec<PathBuf> = dirs
        .iter()
        .map(|p| canonical_path(p))
        .collect::<Result<_, _>>()?;
    for dir in &dirs {
        if dir.exists() && !dir.is_dir() {
            return Err("配置目录指向了文件，请选择其所在文件夹".into());
        }
    }
    let files = files_in(app, &dirs)?
        .into_iter()
        .map(|path| {
            let exists = match std::fs::metadata(&path) {
                Ok(meta) if meta.is_file() => true,
                Ok(_) => return Err(format!("配置文件位置是一个目录：{}", display(&path))),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
                Err(_) => return Err(format!("无法检查配置文件：{}", display(&path))),
            };
            Ok(LocationFile {
                path: display(&path),
                exists,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(LocationChoice {
        directories: declared_dirs.iter().map(|p| display(p)).collect(),
        files,
        source: source.into(),
        needs_client_check: check,
        automatic: false,
    })
}

fn push(choices: &mut Vec<LocationChoice>, next: LocationChoice) {
    if !choices.iter().any(|c| {
        c.files
            .iter()
            .map(|f| &f.path)
            .eq(next.files.iter().map(|f| &f.path))
    }) {
        choices.push(next);
    }
}

pub(super) fn discover(app: &AppType) -> Result<Locations, String> {
    let env = environment(app)?;
    let mut choices = Vec::new();
    let automatic_scan = cfg!(windows)
        && matches!(
            app,
            AppType::Codex | AppType::Claude | AppType::ClaudeDesktop
        )
        && std::env::var_os("CC_SWITCH_TEST_HOME").is_none();
    let observed = if automatic_scan {
        super::codex_runtime::observe(app, &env)
    } else {
        super::codex_runtime::Observation::default()
    };
    let label = match app {
        AppType::Codex => "Codex",
        AppType::ClaudeDesktop => "Claude 桌面版",
        _ => "Claude Code",
    };
    for directories in &observed.directories {
        let mut found = choice(
            app,
            directories.iter().map(PathBuf::from).collect(),
            &format!("{label}实际运行位置（自动识别）"),
            !observed.automatic,
        )?;
        found.automatic = observed.automatic;
        push(&mut choices, found);
    }
    if observed.automatic && choices.len() == 1 {
        return Ok(Locations {
            choices,
            recommended: Some(0),
            notice: observed.notice.unwrap_or_default(),
            automatic_scan,
        });
    }
    let mut ignored_saved_location = false;
    if matches!(app, AppType::ClaudeDesktop) {
        let files =
            crate::claude_desktop_config::soloapi_detected_paths().map_err(|e| e.to_string())?;
        let normal = files[0].parent().ok_or("缺少桌面配置目录")?.to_path_buf();
        let threep = files[1].parent().ok_or("缺少桌面网关目录")?.to_path_buf();
        push(
            &mut choices,
            choice(
                app,
                vec![normal.clone(), threep],
                "Claude Desktop 桌面配置（与 Code 分开）",
                false,
            )?,
        );
        #[cfg(windows)]
        if let Some(parent) = normal.parent() {
            if let Ok(entries) = std::fs::read_dir(parent) {
                for entry in entries.take(512).flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("Claude")
                        && !name.contains("-3p")
                        && entry.path().join("claude_desktop_config.json").is_file()
                    {
                        let paired = parent.join(format!(
                            "Claude-3p{}",
                            name.strip_prefix("Claude").unwrap_or_default()
                        ));
                        push(
                            &mut choices,
                            choice(app, vec![entry.path(), paired], "发现的桌面配置", true)?,
                        );
                    }
                }
            }
        }
        if let Some([normal, threep]) = crate::settings::get_settings().soloapi_desktop_dirs {
            match choice(
                app,
                vec![PathBuf::from(normal), PathBuf::from(threep)],
                "助手以前保存的桌面位置（需核对）",
                true,
            ) {
                Ok(found) => push(&mut choices, found),
                Err(_) => ignored_saved_location = true,
            }
        }
    } else {
        for (source, value) in &env {
            push(
                &mut choices,
                choice(app, vec![PathBuf::from(value)], source, false)?,
            );
        }
        let previous = if matches!(app, AppType::Codex) {
            crate::settings::get_codex_override_dir()
        } else {
            crate::settings::get_claude_override_dir()
        };
        let leaf = if matches!(app, AppType::Codex) {
            ".codex"
        } else {
            ".claude"
        };
        let default = crate::config::get_home_dir().join(leaf);
        match choice(app, vec![default], "系统用户目录", false) {
            Ok(default_choice) => {
                if env.is_empty() || default_choice.files[0].exists {
                    push(&mut choices, default_choice);
                }
            }
            Err(error) => {
                if choices.is_empty() {
                    return Err(error);
                }
                ignored_saved_location = true;
            }
        }
        if let Some(path) = previous {
            match choice(app, vec![path], "助手以前保存的位置（需核对）", true) {
                Ok(found) => push(&mut choices, found),
                Err(_) => ignored_saved_location = true,
            }
        }
        #[cfg(windows)]
        if std::env::var_os("CC_SWITCH_TEST_HOME").is_none() {
            let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
            let root = PathBuf::from(format!(r"{drive}\{leaf}"));
            if root.is_dir() {
                push(
                    &mut choices,
                    choice(app, vec![root], "系统盘根目录下发现的配置（需核对）", true)?,
                );
            }
        }
    }
    let recommended = choices
        .iter()
        .position(|c| c.automatic)
        .or_else(|| (choices.len() == 1).then_some(0));
    let notice = if choices.len() > 1 {
        "发现多个可能的位置。请核对客户端实际打开的全局配置文件后选择；不会按最近修改时间猜测。"
    } else {
        "请核对完整路径。配置不存在时会在导入时创建；缺少配置文件不代表客户端没有安装。"
    };
    Ok(Locations {
        choices,
        recommended,
        notice: if let Some(notice) = observed.notice {
            notice
        } else if ignored_saved_location {
            format!("已忽略无法访问的旧保存或备用位置。{notice}")
        } else {
            notice.into()
        },
        automatic_scan,
    })
}

pub(super) fn inspect_manual(app: &AppType, inputs: Vec<String>) -> Result<LocationChoice, String> {
    let expected = if matches!(app, AppType::Codex) {
        "config.toml"
    } else if matches!(app, AppType::Claude) {
        "settings.json"
    } else {
        "claude_desktop_config.json"
    };
    let dirs = inputs
        .iter()
        .map(|value| {
            let path = PathBuf::from(value.trim());
            if path.is_file() {
                if path.file_name().and_then(|s| s.to_str()) != Some(expected) {
                    return Err(format!(
                        "请选择此客户端的 {expected}，不要选择其他客户端或项目配置"
                    ));
                }
                Ok(path.parent().ok_or("文件没有父目录")?.to_path_buf())
            } else {
                Ok(path)
            }
        })
        .collect::<Result<Vec<_>, String>>()?;
    choice(app, dirs, "手动定位（请从客户端核对）", true)
}

pub(super) fn current_files(app: &AppType) -> Result<Vec<PathBuf>, String> {
    let files = match app {
        AppType::Codex => vec![
            crate::codex_config::get_codex_config_path(),
            crate::codex_config::get_codex_auth_path(),
            crate::codex_config::get_codex_model_catalog_path(),
        ],
        AppType::Claude => vec![crate::config::get_claude_settings_path()],
        AppType::ClaudeDesktop => {
            crate::claude_desktop_config::soloapi_backup_paths().map_err(|e| e.to_string())?
        }
        _ => return Err("不支持此客户端".into()),
    };
    files.iter().map(|p| canonical_path(p)).collect()
}

fn validate_files(files: &[PathBuf], write_check: bool, check_format: bool) -> Result<(), String> {
    for path in files {
        if path.exists() {
            let meta = std::fs::metadata(path).map_err(|_| "无法读取配置文件属性")?;
            if !meta.is_file() || meta.len() > 32 * 1024 * 1024 {
                return Err("配置文件类型异常或超过 32 MB".into());
            }
            if write_check && meta.permissions().readonly() {
                return Err(format!("配置文件只读：{}", display(path)));
            }
            if check_format {
                let data = std::fs::read_to_string(path)
                    .map_err(|_| format!("无法读取配置文件：{}", display(path)))?;
                let valid = if path.extension().is_some_and(|v| v == "toml") {
                    toml::from_str::<toml::Value>(&data).is_ok()
                } else {
                    serde_json::from_str::<serde_json::Value>(&data).is_ok()
                };
                if !valid {
                    return Err(format!("配置格式有误，已停止导入：{}", display(path)));
                }
            }
            if write_check {
                std::fs::OpenOptions::new()
                    .write(true)
                    .open(path)
                    .map_err(|_| format!("没有写入权限：{}", display(path)))?;
            }
        }
        if write_check {
            let requested_parent = path.parent().ok_or("配置文件没有父目录")?;
            let mut parent = requested_parent;
            while !parent.exists() {
                parent = parent.parent().ok_or("配置目录不可访问")?;
            }
            // Creating a directory and creating a file directly in its parent
            // are different Windows ACL rights (notably at a drive root).
            let new_directory = if requested_parent.exists() {
                None
            } else {
                Some(
                    tempfile::Builder::new()
                        .prefix(".soloapi-dir-check-")
                        .tempdir_in(parent)
                        .map_err(|_| format!("无法在此处创建配置目录：{}", display(parent)))?,
                )
            };
            let probe_parent = new_directory.as_ref().map_or(parent, |dir| dir.path());
            let probe = tempfile::Builder::new()
                .prefix(".soloapi-check-")
                .tempfile_in(probe_parent)
                .map_err(|_| format!("没有目录写入权限：{}", display(parent)))?;
            probe
                .close()
                .map_err(|_| "临时权限检测文件清理失败，请检查目录权限")?;
            if let Some(directory) = new_directory {
                directory
                    .close()
                    .map_err(|_| "临时目录检测清理失败，请检查权限")?;
            }
        }
    }
    Ok(())
}

fn fingerprint(confirmation: &Confirmation) -> String {
    let data = serde_json::to_vec(&(
        &confirmation.directories,
        &confirmation.files,
        &confirmation.environment,
        confirmation.automatic,
    ))
    .expect("paths are serializable");
    hex::encode(Sha256::digest(data))
}

fn environment_identity(app: &AppType) -> Result<Vec<(String, String)>, String> {
    let mut values = environment(app)?;
    let resolved = values
        .iter()
        .map(|(source, path)| {
            Ok((
                format!("{source} 实际位置"),
                display(&canonical_path(Path::new(path))?),
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    values.extend(resolved);
    Ok(values)
}

fn in_project(directory: &Path) -> bool {
    directory
        .parent()
        .is_some_and(|parent| parent.ancestors().take(8).any(|p| p.join(".git").exists()))
}

pub(super) fn confirm(
    app: &AppType,
    directories: Vec<String>,
    client_verified: bool,
) -> Result<String, String> {
    super::ensure_closed(app).map_err(|e| e.to_string())?;
    let picked = inspect_manual(app, directories)?;
    // Environment errors still fail closed; a stale/unreadable saved location
    // must not prevent manually selecting an existing, verified global file.
    let environment = environment_identity(app)?;
    let found = discover(app).unwrap_or(Locations {
        choices: vec![],
        recommended: None,
        notice: String::new(),
        automatic_scan: false,
    });
    let known = found.choices.iter().find(|c| {
        c.directories == picked.directories
            || c.files
                .iter()
                .map(|f| &f.path)
                .eq(picked.files.iter().map(|f| &f.path))
    });
    if known.is_none_or(|c| !c.automatic && (c.needs_client_check || found.choices.len() > 1))
        && !client_verified
    {
        return Err("请先确认这是客户端实际使用的全局配置位置；不会自动更改系统环境变量。".into());
    }
    let dirs = picked
        .directories
        .iter()
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    let files = files_in(app, &dirs)?;
    if !matches!(app, AppType::ClaudeDesktop)
        && known.is_none_or(|c| c.needs_client_check)
        && in_project(&dirs[0])
    {
        return Err("这看起来是项目配置，不能用来设置全局模型接入。请选择系统用户目录或客户端 CODEX_HOME / CLAUDE_CONFIG_DIR 指定的位置。".into());
    }
    if known.is_none() && !files[0].is_file() {
        return Err(
            "手动位置没有现有配置文件。请从客户端打开全局配置后定位，或使用检测到的默认位置。"
                .into(),
        );
    }
    validate_files(&files, true, false)?;
    let resolved_dirs = dirs
        .iter()
        .map(|p| canonical_path(p).map(|p| display(&p)))
        .collect::<Result<Vec<_>, _>>()?;
    crate::settings::mutate_settings(|settings| match app {
        AppType::Codex => settings.codex_config_dir = Some(resolved_dirs[0].clone()),
        AppType::Claude => {
            settings.claude_config_dir = Some(resolved_dirs[0].clone());
            settings.soloapi_claude_standard_settings = true;
        }
        AppType::ClaudeDesktop => {
            settings.soloapi_desktop_dirs =
                Some([resolved_dirs[0].clone(), resolved_dirs[1].clone()])
        }
        _ => {}
    })
    .map_err(|e| e.to_string())?;
    if current_files(app)? != files {
        return Err("保存的位置与写入器解析结果不一致，已停止导入".into());
    }
    let confirmation = Confirmation {
        directories: dirs,
        files,
        environment,
        automatic: known.is_some_and(|c| c.automatic),
    };
    let token = fingerprint(&confirmation);
    CONFIRMED
        .lock()
        .map_err(|_| "配置位置状态不可用")?
        .insert(app.as_str().to_owned(), confirmation);
    Ok(token)
}

pub(super) fn require(app: &AppType, token: Option<&str>) -> Result<Vec<PathBuf>, String> {
    let confirmation = CONFIRMED
        .lock()
        .map_err(|_| "配置位置状态不可用")?
        .get(app.as_str())
        .cloned()
        .ok_or("请先确认配置文件位置")?;
    if token.is_some_and(|token| token != fingerprint(&confirmation))
        || current_files(app)? != confirmation.files
        || files_in(app, &confirmation.directories)? != confirmation.files
        || environment_identity(app)? != confirmation.environment
        || (confirmation.automatic
            && super::codex_runtime::captured_directories(app).is_none_or(|dirs| {
                confirmation
                    .directories
                    .iter()
                    .map(|p| canonical_path(p))
                    .collect::<Result<Vec<_>, _>>()
                    .map_or(true, |expected| expected != dirs)
            }))
    {
        return Err("配置位置或环境变量已经变化，请重新检测并确认位置".into());
    }
    Ok(confirmation.files)
}

pub(super) fn forget(app: &AppType) {
    if let Ok(mut confirmed) = CONFIRMED.lock() {
        confirmed.remove(app.as_str());
    }
}

pub(super) fn guard_write(app: &AppType) -> Result<(), AppError> {
    if cfg!(debug_assertions) && std::env::var_os("CC_SWITCH_TEST_HOME").is_some() {
        return Ok(());
    }
    let files = require(app, None).map_err(AppError::Config)?;
    validate_files(&files, true, true).map_err(AppError::Config)
}

pub(super) fn read_back(app: &AppType, token: &str) -> Result<Vec<String>, String> {
    let files = require(app, Some(token))?;
    let required = if matches!(app, AppType::ClaudeDesktop) {
        2
    } else {
        0
    };
    if !files[required].is_file() {
        return Err("导入后没有找到目标配置文件，请保留错误提示并联系支持".into());
    }
    validate_files(&files, false, true)?;
    Ok(files
        .iter()
        .filter(|p| p.is_file())
        .map(|p| display(p))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[serial_test::serial]
    fn confirmed_custom_location_is_used_by_the_real_writer_and_stale_paths_are_rejected() {
        struct HomeGuard(Option<std::ffi::OsString>);
        impl Drop for HomeGuard {
            fn drop(&mut self) {
                CONFIRMED.lock().unwrap().remove("codex");
                match &self.0 {
                    Some(value) => std::env::set_var("CC_SWITCH_TEST_HOME", value),
                    None => std::env::remove_var("CC_SWITCH_TEST_HOME"),
                }
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let _restore = HomeGuard(std::env::var_os("CC_SWITCH_TEST_HOME"));
        std::env::set_var("CC_SWITCH_TEST_HOME", temp.path());
        let _db = crate::secrets::testing::initialize_database().unwrap();
        let normal = temp.path().join(".codex");
        let custom = temp.path().join("custom/.codex");
        for path in [&normal, &custom] {
            std::fs::create_dir_all(path).unwrap();
            std::fs::write(path.join("config.toml"), "model='original'\n").unwrap();
        }
        let token = confirm(
            &AppType::Codex,
            vec![custom.to_string_lossy().into_owned()],
            true,
        )
        .unwrap();
        let selected = require(&AppType::Codex, Some(&token)).unwrap();
        assert_eq!(
            selected[0],
            canonical_path(&custom.join("config.toml")).unwrap()
        );
        crate::codex_config::write_codex_live_config_atomic(Some("model='connected'\n")).unwrap();
        assert!(std::fs::read_to_string(custom.join("config.toml"))
            .unwrap()
            .contains("connected"));
        assert_eq!(
            std::fs::read_to_string(normal.join("config.toml")).unwrap(),
            "model='original'\n"
        );
        assert!(read_back(&AppType::Codex, &token).is_ok());
        crate::settings::mutate_settings(|settings| {
            settings.codex_config_dir = Some(normal.to_string_lossy().into_owned())
        })
        .unwrap();
        assert!(require(&AppType::Codex, Some(&token)).is_err());
        crate::settings::mutate_settings(|settings| {
            settings.codex_config_dir =
                Some(normal.join("config.toml").to_string_lossy().into_owned())
        })
        .unwrap();
        let found = discover(&AppType::Codex).unwrap();
        assert!(found.notice.contains("忽略"));
        assert_eq!(found.choices.len(), 1);
        assert_eq!(
            found.choices[0].files[0].path,
            display(&canonical_path(&normal.join("config.toml")).unwrap())
        );
    }

    #[test]
    fn discovery_preserves_unicode_and_does_not_create_missing_files() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("中文用户").join(".codex");
        let found = choice(&AppType::Codex, vec![dir.clone()], "默认目录", false).unwrap();
        assert!(found.files[0].path.contains("中文用户"));
        assert!(found.files[0].path.ends_with("config.toml"));
        assert!(found.files.iter().all(|f| !f.exists));
        assert!(!dir.exists());
    }

    #[test]
    fn two_existing_locations_remain_distinct_and_duplicates_are_merged() {
        let temp = tempfile::tempdir().unwrap();
        let mut choices = Vec::new();
        for name in ["profile", "root-drive", "profile"] {
            let dir = temp.path().join(name).join(".codex");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("config.toml"), "model='example'\n").unwrap();
            push(
                &mut choices,
                choice(&AppType::Codex, vec![dir], name, false).unwrap(),
            );
        }
        assert_eq!(choices.len(), 2);
        assert!(choices.iter().all(|c| c.files[0].exists));
        assert_ne!(choices[0].directories, choices[1].directories);
    }

    #[test]
    fn manual_selection_rejects_the_other_clients_config_file() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("settings.json");
        std::fs::write(&file, "{}").unwrap();
        assert!(
            inspect_manual(&AppType::Codex, vec![file.to_string_lossy().into_owned()]).is_err()
        );
        assert!(canonical_path(Path::new("relative/.codex")).is_err());
        assert!(canonical_path(&temp.path().join("../other")).is_err());
    }

    #[test]
    fn desktop_and_code_resolve_different_file_sets() {
        let temp = tempfile::tempdir().unwrap();
        let desktop = files_in(
            &AppType::ClaudeDesktop,
            &[temp.path().join("Claude"), temp.path().join("Claude-3p")],
        )
        .unwrap();
        let code = files_in(&AppType::Claude, &[temp.path().join(".claude")]).unwrap();
        assert_eq!(desktop.len(), 4);
        assert!(desktop.iter().all(|p| !code.contains(p)));
        assert!(desktop[2]
            .to_string_lossy()
            .contains(crate::claude_desktop_config::PROFILE_ID));
        assert!(code[0].ends_with("settings.json"));
    }

    #[test]
    fn invalid_existing_config_is_not_overwritten_by_permission_check() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("config.toml");
        let original = "broken = [";
        std::fs::write(&file, original).unwrap();
        assert!(validate_files(&[file.clone()], true, true).is_err());
        assert!(validate_files(&[file.clone()], true, false).is_ok());
        assert_eq!(std::fs::read_to_string(file).unwrap(), original);
    }

    #[test]
    fn permission_probe_is_removed_and_environment_changes_invalidate_fingerprint() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("config.toml");
        std::fs::write(&file, "model='example'\n").unwrap();
        validate_files(&[file.clone()], true, true).unwrap();
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
        let first = Confirmation {
            directories: vec![temp.path().to_path_buf()],
            files: vec![file.clone()],
            environment: vec![("CODEX_HOME".into(), "one".into())],
            automatic: false,
        };
        let second = Confirmation {
            directories: vec![temp.path().to_path_buf()],
            files: vec![file],
            environment: vec![("CODEX_HOME".into(), "two".into())],
            automatic: false,
        };
        assert_ne!(fingerprint(&first), fingerprint(&second));
    }

    #[test]
    fn a_directory_in_place_of_config_is_rejected() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(temp.path().join("config.toml")).unwrap();
        assert!(choice(
            &AppType::Codex,
            vec![temp.path().to_path_buf()],
            "test",
            false
        )
        .is_err());
    }

    #[test]
    fn checking_a_new_config_location_does_not_create_the_target_directory() {
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("new/.codex/config.toml");
        validate_files(&[target.clone()], true, false).unwrap();
        assert!(!target.parent().unwrap().exists());
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
    }

    #[test]
    fn project_config_is_not_mistaken_for_a_global_client_home() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        std::fs::create_dir_all(project.join(".codex")).unwrap();
        std::fs::write(project.join(".git"), "gitdir: placeholder").unwrap();
        assert!(in_project(&project.join(".codex")));
        assert!(!in_project(&temp.path().join("user/.codex")));
    }
}
