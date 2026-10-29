//! WorkBuddy and official DSH adapters. Runtime evidence is required before every write.
use super::{desktop_formats as formats, paths};
use crate::{app_config::AppType, store::AppState};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::SystemTime,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(super) enum Kind {
    WorkBuddy,
    Dsh,
}
impl Kind {
    pub fn parse(app: &str) -> Option<Self> {
        match app {
            "workbuddy" => Some(Self::WorkBuddy),
            "dsh" => Some(Self::Dsh),
            _ => None,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::WorkBuddy => "workbuddy",
            Self::Dsh => "dsh",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::WorkBuddy => "WorkBuddy",
            Self::Dsh => "官方 DSH 桌面版",
        }
    }
    fn backup_id(self) -> u8 {
        match self {
            Self::WorkBuddy => 4,
            Self::Dsh => 5,
        }
    }
    fn env_name(self) -> &'static str {
        match self {
            Self::WorkBuddy => "WORKBUDDY_CONFIG_DIR",
            Self::Dsh => "DSH_HOME",
        }
    }
    pub fn download(self) -> &'static str {
        match self {
            Self::WorkBuddy => "https://www.codebuddy.cn/work/",
            Self::Dsh => "https://www.deepseek.com/download/",
        }
    }
}

#[derive(Default, Deserialize)]
struct Probe {
    supported: bool,
    unreadable: usize,
    engines: usize,
    matches: Vec<Engine>,
    blocked: Option<String>,
}
#[derive(Deserialize)]
struct Engine {
    directory: String,
    executable: String,
    version: String,
}
#[derive(Clone)]
struct Location {
    declared: PathBuf,
    root: PathBuf,
    executable: PathBuf,
    version: String,
    executable_stamp: (u64, SystemTime),
    files: Vec<PathBuf>,
    token: Option<String>,
}
static LOCATIONS: LazyLock<Mutex<HashMap<Kind, Location>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn supported_version(kind: Kind, version: &str) -> bool {
    match kind {
        Kind::WorkBuddy => version.starts_with("5.8."),
        Kind::Dsh => {
            version == "0.2.1" || version.starts_with("0.2.1.") || version.starts_with("0.2.1-")
        }
    }
}
fn executable_stamp(path: &Path) -> Result<(u64, SystemTime), String> {
    let m = std::fs::metadata(path).map_err(|_| "目标软件已移动或卸载，请重新启动识别")?;
    Ok((m.len(), m.modified().map_err(|_| "无法核对软件版本")?))
}
fn scan(kind: Kind) -> Result<Probe, String> {
    #[cfg(windows)]
    {
        let script = format!(
            "$SoloClient='{}';\n{}",
            kind.id(),
            include_str!("codex-location.ps1")
        );
        serde_json::from_str(&super::powershell(&script)?)
            .map_err(|_| "未能读取客户端运行位置，请重新打开后识别".into())
    }
    #[cfg(not(windows))]
    {
        let _ = kind;
        Err("WorkBuddy / DSH 自动配置当前仅支持 Windows x64".into())
    }
}
fn files(kind: Kind, root: &Path) -> Result<Vec<PathBuf>, String> {
    let root = paths::canonical_path(root)?;
    let candidates = match kind {
        Kind::WorkBuddy => vec![root.join("models.json")],
        Kind::Dsh => vec![
            root.join("profiles/desktop/cordis.patch.yml"),
            root.join(".credentials.yaml"),
        ],
    };
    candidates
        .into_iter()
        .map(|p| {
            if std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err("配置文件是符号链接，已停止替换".into());
            }
            let resolved = paths::canonical_path(&p)?;
            if !resolved.starts_with(&root) {
                return Err("配置文件离开了已识别的数据目录，已停止写入".into());
            }
            Ok(resolved)
        })
        .collect()
}
fn valid_location(kind: Kind, l: &Location) -> Result<(), String> {
    if paths::canonical_path(&l.declared)? != l.root
        || files(kind, &l.root)? != l.files
        || executable_stamp(&l.executable)? != l.executable_stamp
    {
        return Err("软件版本或配置目录已变化，请重新启动软件并识别".into());
    }
    Ok(())
}
fn remember(kind: Kind, probe: Probe, saved: &mut Option<Location>) -> Result<(), String> {
    if !probe.supported || probe.unreadable > 0 || probe.blocked.is_some() {
        *saved = None;
        return Err("无法核实官方客户端身份或主进程与后台目录；请只打开目标软件后重新识别".into());
    }
    if probe.engines == 0 {
        if let Some(location) = saved {
            valid_location(kind, location)?;
        }
        return Ok(());
    }
    if probe.matches.len() != 1 {
        *saved = None;
        return Err("存在多个独立客户端环境，请只保留要配置的软件后重新识别".into());
    }
    let e = probe.matches.into_iter().next().expect("one match");
    if !supported_version(kind, &e.version) {
        *saved = None;
        return Err(format!(
            "{} {} 的配置结构尚未适配，请联系支持；原配置未改动",
            kind.label(),
            e.version
        ));
    }
    let declared = PathBuf::from(e.directory);
    let root = paths::canonical_path(&declared)?;
    if !root.is_dir() {
        return Err("客户端尚未建立数据目录，请等待启动完成后重新识别".into());
    }
    if kind == Kind::Dsh && !root.join("profiles/desktop/package.json").is_file() {
        return Err("没有官方桌面版 profile，不能把网页版配置当作桌面版".into());
    }
    let executable = paths::canonical_path(Path::new(&e.executable))?;
    let stamp = executable_stamp(&executable)?;
    let token = saved
        .as_ref()
        .filter(|old| {
            old.root == root && old.executable == executable && old.executable_stamp == stamp
        })
        .and_then(|old| old.token.clone());
    *saved = Some(Location {
        files: files(kind, &root)?,
        declared,
        root,
        executable,
        executable_stamp: stamp,
        version: e.version,
        token,
    });
    Ok(())
}
pub(super) fn discover(kind: Kind) -> Result<paths::Locations, String> {
    let probe = scan(kind)?;
    let running = probe.engines > 0;
    let mut cache = LOCATIONS.lock().map_err(|_| "位置缓存不可用")?;
    let mut location = cache.remove(&kind);
    let result = remember(kind, probe, &mut location);
    if result.is_err() {
        location = None;
    }
    let notice = match result {
        Err(error) => error,
        Ok(()) if location.is_some() && running => format!(
            "已识别 {} 实际配置目录。请保存工作并从应用菜单完全退出，助手会自动继续。",
            kind.label()
        ),
        Ok(()) if location.is_some() => "已记住实际配置目录，软件退出后可继续接入。".into(),
        Ok(()) => format!(
            "请先启动一次{}，助手将自动扫描配置位置，无需选择文件。",
            kind.label()
        ),
    };
    let choices = location
        .as_ref()
        .map(|l| {
            vec![paths::LocationChoice {
                directories: vec![paths::display(&l.declared)],
                files: l
                    .files
                    .iter()
                    .map(|p| paths::LocationFile {
                        path: paths::display(p),
                        exists: p.is_file(),
                    })
                    .collect(),
                source: format!("{} {} 实际运行位置", kind.label(), l.version),
                needs_client_check: false,
                automatic: true,
            }]
        })
        .unwrap_or_default();
    if let Some(location) = location {
        cache.insert(kind, location);
    }
    Ok(paths::Locations {
        recommended: (!choices.is_empty()).then_some(0),
        choices,
        notice,
        automatic_scan: true,
    })
}
pub(super) fn ensure_closed(kind: Kind) -> Result<(), String> {
    let p = scan(kind)?;
    if !p.supported || p.unreadable > 0 || p.blocked.is_some() {
        return Err("无法确认客户端已退出，配置未改动".into());
    }
    if p.engines > 0 {
        return Err(format!(
            "{}及其后台仍在运行，请先保存工作并完全退出",
            kind.label()
        ));
    }
    Ok(())
}

/// Read-only homepage check; never confirms a location or writes a configuration.
pub(super) fn connection_runtime(kind: Kind, expected: &[PathBuf]) -> Result<bool, String> {
    let p = scan(kind)?;
    if !p.supported || p.unreadable > 0 || p.blocked.is_some() {
        return Err("暂时无法确认正在运行的软件配置位置".into());
    }
    if p.engines == 0 {
        return Ok(false);
    }
    if p.matches.len() != 1
        || files(
            kind,
            &paths::canonical_path(Path::new(&p.matches[0].directory))?,
        )? != expected
    {
        return Err("正在运行的软件使用另一配置目录，或存在多个环境；保存的配置仍保留".into());
    }
    Ok(true)
}
fn read_files(files: &[PathBuf]) -> Result<Vec<Option<Vec<u8>>>, String> {
    files
        .iter()
        .map(|p| match std::fs::metadata(p) {
            Ok(m) if m.is_file() && m.len() <= 32 * 1024 * 1024 => std::fs::read(p)
                .map(Some)
                .map_err(|_| "无法读取配置文件".into()),
            Ok(_) => Err("配置文件类型或大小异常".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err("没有读取配置文件的权限".into()),
        })
        .collect()
}
pub(super) fn confirm(kind: Kind, directories: Vec<String>) -> Result<String, String> {
    ensure_closed(kind)?;
    let mut cache = LOCATIONS.lock().map_err(|_| "位置缓存不可用")?;
    let l = cache
        .get_mut(&kind)
        .ok_or("请先启动软件，让助手自动识别实际位置")?;
    valid_location(kind, l)?;
    if directories.len() != 1 || paths::canonical_path(Path::new(&directories[0]))? != l.root {
        return Err("所选目录不匹配实际运行位置".into());
    }
    for p in &l.files {
        if p.exists() {
            std::fs::OpenOptions::new()
                .write(true)
                .open(p)
                .map_err(|_| "没有配置写入权限，请检查软件是否完全退出")?;
        }
        let parent = p.parent().ok_or("配置目录无效")?;
        if !parent.is_dir() {
            return Err("配置目录缺失，请重新启动软件完成初始化".into());
        }
        tempfile::Builder::new()
            .prefix(".soloapi-check-")
            .tempfile_in(parent)
            .map_err(|_| "没有配置目录写入权限")?;
    }
    let token = hex::encode(Sha256::digest(
        format!("{}:{:?}:{:?}", kind.id(), l.files, SystemTime::now()).as_bytes(),
    ));
    l.token = Some(token.clone());
    Ok(token)
}
fn location(kind: Kind, token: &str) -> Result<Location, String> {
    let cache = LOCATIONS.lock().map_err(|_| "位置缓存不可用")?;
    let l = cache.get(&kind).ok_or("请先重新启动软件并扫描配置位置")?;
    if l.token.as_deref() != Some(token) || token.is_empty() {
        return Err("配置位置确认已失效，请重新识别".into());
    }
    valid_location(kind, l)?;
    Ok(l.clone())
}

pub(super) fn connect(
    state: &AppState,
    kind: Kind,
    provider_id: &str,
    source_app: &str,
    model: &str,
    token: &str,
) -> Result<Value, String> {
    ensure_closed(kind)?;
    let l = location(kind, token)?;
    let source = match source_app {
        "codex" => AppType::Codex,
        "claude" => AppType::Claude,
        "gemini" => AppType::Gemini,
        "grokbuild" => AppType::GrokBuild,
        _ => return Err("分组来源不受支持".into()),
    };
    let provider = state
        .db
        .get_provider_by_id(provider_id, source_app)
        .map_err(|_| "读取所选分组失败")?
        .ok_or("所选分组不存在，请刷新")?;
    if !crate::relay::is_managed(provider_id)
        || provider
            .website_url
            .as_deref()
            .is_none_or(|u| super::validate_origin(u).is_err())
    {
        return Err("只允许使用已登录的 SoloAPI 分组".into());
    }
    super::catalog::ensure_provider_account(state, &provider)?;
    let configured_base = crate::proxy::providers::get_adapter(&source)
        .ok_or("分组协议不受支持")?
        .extract_base_url(&provider)
        .map_err(|_| "无法核对分组实际服务地址，请刷新分组")?;
    super::validate_origin(&configured_base)
        .map_err(|_| "该分组的地址已被手动改为其他服务，不能把它的密钥导入 SoloAPI")?;
    let models = crate::relay::model_catalog::available_models(&provider);
    if !formats::text_model(model) || !models.iter().any(|m| m == model) {
        return Err("模型不在该分组的完整文本模型目录中，请刷新后重新选择".into());
    }
    let key = crate::relay::provider_config::extract_api_key(&provider.settings_config, &source)
        .ok_or("缺少分组密钥，请重新登录或刷新")?;
    let before = read_files(&l.files)?;
    let launch = super::connections::Launch {
        executable: l.executable.clone(),
        directory: l.declared.clone(),
        executable_hash: super::connections::file_hash(&l.executable)?,
    };
    let after = match kind {
        Kind::WorkBuddy => vec![formats::workbuddy_models(
            before[0].as_deref(),
            &models
                .into_iter()
                .filter(|m| formats::text_model(m))
                .collect::<Vec<_>>(),
            &key,
            &provider.name,
        )?],
        Kind::Dsh => {
            let (patch, credentials) = formats::dsh_models(
                before[0].as_deref(),
                before[1].as_deref(),
                &super::model_sync::inventory("dsh", &provider)?,
                model,
                &key,
                source_app,
            )?;
            vec![patch, credentials]
        }
    };
    super::backup::write_desktop(
        state.db.secret_session(),
        kind.backup_id(),
        &l.files,
        &before,
        &after,
        || {
            ensure_closed(kind)?;
            valid_location(kind, &l)
        },
    )?;
    let connection_id = super::connections::record(
        state,
        kind.id(),
        &provider,
        model,
        l.files.clone(),
        Some(launch),
    )
    .map_err(|e| format!("配置已写入，但首页记录未保存：{e}"))?;
    Ok(
        json!({"status":"switched","connectionId":connection_id,"modelCount":super::model_sync::inventory(kind.id(), &provider)?.len(),"writtenFiles":l.files.iter().map(|p|paths::display(p)).collect::<Vec<_>>()}),
    )
}
pub(super) fn restore(state: &AppState, kind: Kind, token: &str) -> Result<String, String> {
    let l = location(kind, token)?;
    super::backup::restore_desktop(
        state.db.secret_session(),
        kind.backup_id(),
        &l.files,
        || {
            ensure_closed(kind)?;
            valid_location(kind, &l)
        },
    )?;
    super::connections::forget(state, kind.id(), &l.files)?;
    if let Ok(mut cache) = LOCATIONS.lock() {
        if let Some(l) = cache.get_mut(&kind) {
            l.token = None;
        }
    }
    Ok("已恢复此位置首次接入前的模型配置和凭据。请重新打开软件确认。".into())
}

/// Verify the configuration that was actually written, not an unrelated cached provider.
pub(super) fn read_connection(
    kind: Kind,
    token: &str,
    selected: Option<&str>,
) -> Result<(String, String, String, &'static str), String> {
    let l = location(kind, token)?;
    let bytes = read_files(&l.files)?;
    match kind {
        Kind::WorkBuddy => {
            let root: Value =
                serde_json::from_slice(bytes[0].as_deref().ok_or("WorkBuddy 配置不存在")?)
                    .map_err(|_| "WorkBuddy 配置无法读取")?;
            let models = root
                .as_array()
                .or_else(|| root.get("models").and_then(Value::as_array))
                .ok_or("模型列表格式不受支持")?;
            let entry = models
                .iter()
                .find(|m| m["id"].as_str() == selected && m["vendor"] == "SoloAPI")
                .ok_or("未找到已写入的 SoloAPI 模型，请重新应用配置")?;
            if entry["url"] != "https://api.soloapi.cc/v1/chat/completions"
                || entry["disabled"] == true
            {
                return Err("模型地址或启用状态已改变，请重新应用配置".into());
            }
            let key = entry["apiKey"]
                .as_str()
                .filter(|key| key.starts_with("sk-"))
                .ok_or("密钥已受 WorkBuddy 保护或不可直接读取，请在 WorkBuddy 中验证")?;
            Ok((
                "https://api.soloapi.cc/v1".into(),
                key.into(),
                selected.ok_or("请选择模型")?.into(),
                "chat",
            ))
        }
        Kind::Dsh => {
            let patch: serde_yaml::Value =
                serde_yaml::from_slice(bytes[0].as_deref().ok_or("DSH 配置不存在")?)
                    .map_err(|_| "DSH 配置格式有误")?;
            let keys: serde_yaml::Value =
                serde_yaml::from_slice(bytes[1].as_deref().ok_or("DSH 凭据不存在")?)
                    .map_err(|_| "DSH 凭据格式有误")?;
            let entries = patch.as_sequence().ok_or("DSH 配置格式不受支持")?;
            let entry = entries
                .iter()
                .find(|v| v.get("id").and_then(serde_yaml::Value::as_str) == Some("llm-pi-ai"))
                .ok_or("DSH 尚无助手配置")?;
            let p = &entry["config"]["providers"][formats::DSH_PROVIDER];
            if p["apiKeyEnv"].as_str() != Some(formats::DSH_KEY) {
                return Err("DSH 凭据引用已改变，请重新应用配置".into());
            }
            let wire = match p["api"].as_str() {
                Some("openai-responses") => "codex",
                Some("anthropic-messages") => "claude",
                Some("openai-completions") => "chat",
                _ => return Err("DSH 协议已改变".into()),
            };
            Ok((
                p["baseURL"].as_str().ok_or("缺少 DSH 地址")?.into(),
                keys["refs"][formats::DSH_KEY]
                    .as_str()
                    .ok_or("缺少 DSH 分组密钥")?
                    .into(),
                entries
                    .iter()
                    .find(|e| e["id"].as_str() == Some("agent-default-model"))
                    .and_then(|e| e["config"]["model"].as_str())
                    .ok_or("缺少 DSH 默认模型")?
                    .into(),
                wire,
            ))
        }
    }
}
pub(super) fn open(kind: Kind, token: Option<&str>) -> Result<(), String> {
    if let Some(token) = token {
        let l = location(kind, token)?;
        std::process::Command::new(&l.executable)
            .env(kind.env_name(), &l.declared)
            .spawn()
            .map_err(|_| "无法打开目标软件，请从开始菜单启动")?;
        return Ok(());
    }
    #[cfg(windows)]
    {
        let name = match kind {
            Kind::WorkBuddy => "WorkBuddy",
            Kind::Dsh => "DeepSeek Harness",
        };
        super::powershell(&format!("$ErrorActionPreference='Stop'; $e=@(Get-StartApps | Where-Object {{$_.Name -eq '{name}'}}); if($e.Count -ne 1){{throw 'ambiguous installation'}}; Start-Process explorer.exe -WindowStyle Hidden -ArgumentList ('shell:AppsFolder\\'+$e[0].AppID)"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("此客户端自动接入当前仅支持 Windows".into())
    }
}

fn validate_saved_directory(
    kind: Kind,
    directory: &Path,
    expected_files: &[PathBuf],
) -> Result<(), String> {
    if !directory.is_dir() || files(kind, &paths::canonical_path(directory)?)? != expected_files {
        return Err("已配置的目录已移动，请重新识别位置".into());
    }
    Ok(())
}

pub(super) fn open_saved(
    kind: Kind,
    executable: &Path,
    directory: &Path,
    expected_files: &[PathBuf],
) -> Result<(), String> {
    validate_saved_directory(kind, directory, expected_files)?;
    std::process::Command::new(executable)
        .env(kind.env_name(), directory)
        .spawn()
        .map_err(|_| "无法打开软件，请从原快捷方式启动")?;
    Ok(())
}
pub(super) fn preflight(kind: Kind) -> Result<super::Readiness, String> {
    let p = scan(kind)?;
    let running = p.engines > 0;
    #[cfg(windows)]
    let registered = {
        let n = match kind {
            Kind::WorkBuddy => "WorkBuddy",
            Kind::Dsh => "DeepSeek Harness",
        };
        super::powershell(&format!(
            "[bool](Get-StartApps | Where-Object {{$_.Name -eq '{n}'}})"
        ))? == "True"
    };
    #[cfg(not(windows))]
    let registered = false;
    let captured = LOCATIONS
        .lock()
        .map_err(|_| "位置缓存不可用")?
        .get(&kind)
        .is_some_and(|l| valid_location(kind, l).is_ok());
    let installed = registered || running || captured;
    Ok(super::Readiness {
        installed,
        running,
        can_configure: installed
            && !running
            && p.supported
            && p.unreadable == 0
            && p.blocked.is_none(),
        message: if running {
            format!(
                "{}正在运行，先扫描位置，再保存工作并完全退出。",
                kind.label()
            )
        } else if installed {
            "软件已退出；请完成运行位置确认后继续。".into()
        } else {
            format!("尚未检测到{}，请先安装官方版本。", kind.label())
        },
        download_url: kind.download(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_launch_accepts_normal_windows_path_and_rejects_a_different_directory() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let expected = files(Kind::WorkBuddy, first.path()).unwrap();
        assert!(validate_saved_directory(Kind::WorkBuddy, first.path(), &expected).is_ok());
        assert!(validate_saved_directory(Kind::WorkBuddy, second.path(), &expected).is_err());
    }
    #[test]
    fn version_gate_and_media_filter_are_conservative() {
        assert!(supported_version(Kind::WorkBuddy, "5.8.3.0"));
        assert!(!supported_version(Kind::WorkBuddy, "6.0.0"));
        assert!(supported_version(Kind::Dsh, "0.2.1.0"));
        assert!(!formats::text_model("gemini-embedding-001"));
        assert!(!formats::text_model("grok-imagine-video"));
        assert!(formats::text_model("deepseek-v4-pro"));
    }
    #[test]
    fn unreadable_or_ambiguous_runtime_never_becomes_a_location() {
        let mut saved = None;
        assert!(remember(
            Kind::Dsh,
            Probe {
                supported: true,
                engines: 2,
                ..Default::default()
            },
            &mut saved
        )
        .is_err());
        assert!(saved.is_none());
        assert!(remember(
            Kind::WorkBuddy,
            Probe {
                supported: true,
                unreadable: 1,
                ..Default::default()
            },
            &mut saved
        )
        .is_err());
    }
}
