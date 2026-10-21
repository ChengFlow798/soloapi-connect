//! Read-only runtime locations for three distinct clients, retained during exit.
use crate::app_config::AppType;
use serde::Deserialize;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{LazyLock, Mutex},
};

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Probe {
    supported: bool,
    unreadable: usize,
    engines: usize,
    matches: Vec<Engine>,
    blocked: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Engine {
    directory: String,
    second_directory: Option<String>,
}

#[derive(Clone)]
struct Evidence {
    app: String,
    declared: Vec<String>,
    resolved: Vec<PathBuf>,
    environment: Vec<(String, String)>,
}
static CAPTURED: LazyLock<Mutex<HashMap<String, Evidence>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Default)]
pub(super) struct Observation {
    pub directories: Vec<Vec<String>>,
    pub automatic: bool,
    pub notice: Option<String>,
}

fn resolve_client(
    app: &AppType,
    probe: Probe,
    environment: &[(String, String)],
    cache: &mut Option<Evidence>,
) -> Observation {
    let mut directories: Vec<(Vec<String>, Vec<PathBuf>)> = Vec::new();
    let mut invalid = false;
    for engine in probe.matches {
        let mut declared = vec![engine.directory];
        if let Some(second) = engine.second_directory {
            declared.push(second);
        }
        if declared.len()
            != if matches!(app, AppType::ClaudeDesktop) {
                2
            } else {
                1
            }
        {
            invalid = true;
            continue;
        }
        let resolved = declared
            .iter()
            .map(|p| super::paths::canonical_path(std::path::Path::new(p)))
            .collect::<Result<Vec<_>, _>>();
        match resolved {
            Ok(paths)
                if paths
                    .iter()
                    .all(|p| p.is_dir() || (!matches!(app, AppType::Codex) && !p.exists()))
                    && (paths.len() == 1 || paths[0] != paths[1]) =>
            {
                if !directories.iter().any(|(_, resolved)| resolved == &paths) {
                    directories.push((declared, paths));
                }
            }
            _ => invalid = true,
        }
    }
    let label = match app {
        AppType::Codex => "Codex",
        AppType::ClaudeDesktop => "Claude 桌面版",
        _ => "Claude Code",
    };
    if probe.supported
        && probe.unreadable == 0
        && !invalid
        && probe.engines == 0
        && probe.blocked.is_none()
    {
        if let Some(old) = cache.as_ref().filter(|old| {
            old.app == app.as_str()
                && old.environment == environment
                && old
                    .declared
                    .iter()
                    .map(|p| super::paths::canonical_path(std::path::Path::new(p)))
                    .collect::<Result<Vec<_>, _>>()
                    .is_ok_and(|paths| paths == old.resolved)
        }) {
            return Observation {
                directories: vec![old.declared.clone()],
                automatic: true,
                notice: Some(format!(
                    "已记住本次{label}实际使用的位置。完全退出后，助手会自动检查并继续。"
                )),
            };
        }
    }
    *cache = None;
    let automatic = probe.supported
        && probe.unreadable == 0
        && !invalid
        && probe.engines > 0
        && probe.blocked.is_none()
        && directories.len() == 1;
    if automatic {
        *cache = Some(Evidence {
            app: app.as_str().into(),
            declared: directories[0].0.clone(),
            resolved: directories[0].1.clone(),
            environment: environment.to_vec(),
        });
    }
    Observation {
        directories: directories
            .into_iter()
            .map(|(declared, _)| declared)
            .collect(),
        automatic,
        notice: Some(if probe.blocked.as_deref() == Some("managed-route") {
            "检测到管理员统一的 Claude 桌面连接设置，本地配置无法覆盖。请联系管理员或 SoloAPI 客服，无需自行查找文件。".into()
        } else if probe.blocked.as_deref() == Some("settings-override") {
            "检测到 Claude Code 专用启动设置。请通过助手打开标准 Claude Code 后重新识别，无需选择路径。".into()
        } else if probe.blocked.as_deref() == Some("custom-desktop") {
            "检测到 Claude 桌面版专用数据环境，已暂停自动接入。请打开标准桌面版或联系支持，无需自行查找文件。".into()
        } else if automatic {
            format!("已从正在运行的{label}自动找到配置位置。请保存工作并完全退出相关后台进程，助手会自动继续。")
        } else if probe.unreadable > 0 || invalid || !probe.supported {
            format!("自动识别暂未完成。请打开{label}后重新识别；若仍无法读取，请联系支持，无需自行查找文件。")
        } else if probe.engines > 0 {
            format!("检测到多个{label}独立环境。请只保留要接入的客户端，关闭其他环境后重新识别，无需选择路径。")
        } else {
            format!("请先打开一次{label}，助手会自动识别实际配置位置。识别完成后再完全退出，无需自行查找文件。")
        }),
    }
}

pub(super) fn observe(app: &AppType, environment: &[(String, String)]) -> Observation {
    if std::env::var_os("CC_SWITCH_TEST_HOME").is_some() {
        return Observation::default();
    }
    #[cfg(windows)]
    {
        let Ok(mut cache) = CAPTURED.lock() else {
            return Observation::default();
        };
        let script = format!(
            "$SoloClient='{}';\n{}",
            app.as_str(),
            include_str!("codex-location.ps1")
        );
        let probe = super::powershell(&script)
            .ok()
            .and_then(|data| serde_json::from_str::<Probe>(&data).ok())
            .unwrap_or_default();
        let mut captured = cache.remove(app.as_str());
        let found = resolve_client(app, probe, environment, &mut captured);
        if let Some(captured) = captured {
            cache.insert(app.as_str().into(), captured);
        }
        found
    }
    #[cfg(not(windows))]
    {
        let _ = (app, environment);
        Observation::default()
    }
}

pub(super) fn captured_directories(app: &AppType) -> Option<Vec<PathBuf>> {
    let cache = CAPTURED.lock().ok()?;
    let old = cache.get(app.as_str())?;
    let current = old
        .declared
        .iter()
        .map(|p| super::paths::canonical_path(std::path::Path::new(p)))
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    (current == old.resolved).then_some(current)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn resolve(
        probe: Probe,
        environment: &[(String, String)],
        cache: &mut Option<Evidence>,
    ) -> Observation {
        resolve_client(&AppType::Codex, probe, environment, cache)
    }
    fn probe(paths: &[&std::path::Path]) -> Probe {
        Probe {
            supported: true,
            engines: paths.len(),
            matches: paths
                .iter()
                .map(|path| Engine {
                    directory: path.to_string_lossy().into_owned(),
                    second_directory: None,
                })
                .collect(),
            ..Default::default()
        }
    }
    #[test]
    fn unique_runtime_location_survives_exit_but_not_environment_change() {
        let home = tempfile::tempdir().unwrap();
        let mut cache = None;
        assert!(resolve(probe(&[home.path(), home.path()]), &[], &mut cache).automatic);
        assert!(resolve(probe(&[]), &[], &mut cache).automatic);
        assert!(
            !resolve(
                probe(&[]),
                &[("User CODEX_HOME".into(), "changed".into())],
                &mut cache
            )
            .automatic
        );
        assert!(cache.is_none());
    }
    #[test]
    fn multiple_live_environments_or_unreadable_processes_are_not_guessed() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let mut cache = None;
        let found = resolve(probe(&[first.path(), second.path()]), &[], &mut cache);
        assert!(!found.automatic);
        assert_eq!(found.directories.len(), 2);
        assert!(resolve(probe(&[first.path()]), &[], &mut cache).automatic);
        let mut unknown = probe(&[first.path()]);
        unknown.unreadable = 1;
        assert!(!resolve(unknown, &[], &mut cache).automatic);
        assert!(cache.is_none());
    }
    #[test]
    fn missing_or_invalid_runtime_directory_does_not_become_a_creation_target() {
        let mut cache = None;
        assert!(
            !resolve(
                Probe {
                    supported: true,
                    engines: 1,
                    matches: vec![Engine {
                        directory: "relative/.codex".into(),
                        second_directory: None
                    }],
                    ..Default::default()
                },
                &[],
                &mut cache
            )
            .automatic
        );
        assert!(cache.is_none());
    }
    #[test]
    fn code_runtime_can_identify_a_first_use_directory_without_creating_it() {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join("missing-code");
        let mut cache = None;
        assert!(resolve_client(&AppType::Claude, probe(&[&target]), &[], &mut cache).automatic);
        assert!(!target.exists());
        assert!(resolve_client(&AppType::Claude, probe(&[]), &[], &mut cache).automatic);
    }
    fn desktop_probe(normal: &std::path::Path, gateway: &std::path::Path) -> Probe {
        Probe {
            supported: true,
            engines: 1,
            matches: vec![Engine {
                directory: normal.to_string_lossy().into_owned(),
                second_directory: Some(gateway.to_string_lossy().into_owned()),
            }],
            ..Default::default()
        }
    }
    #[test]
    fn desktop_pairs_are_preserved_after_exit_and_never_reused_by_code() {
        let root = tempfile::tempdir().unwrap();
        let normal = root.path().join("Claude");
        let gateway = root.path().join("Claude-3p");
        let mut cache = None;
        let found = resolve_client(
            &AppType::ClaudeDesktop,
            desktop_probe(&normal, &gateway),
            &[],
            &mut cache,
        );
        assert!(found.automatic);
        assert_eq!(found.directories[0].len(), 2);
        assert!(!normal.exists());
        assert!(!gateway.exists());
        assert!(resolve_client(&AppType::ClaudeDesktop, probe(&[]), &[], &mut cache).automatic);
        assert!(!resolve_client(&AppType::Claude, probe(&[]), &[], &mut cache).automatic);
        assert!(cache.is_none());
    }
    #[test]
    fn desktop_requires_two_distinct_directories_and_code_requires_one() {
        let root = tempfile::tempdir().unwrap();
        let mut cache = None;
        assert!(
            !resolve_client(
                &AppType::ClaudeDesktop,
                probe(&[root.path()]),
                &[],
                &mut cache
            )
            .automatic
        );
        assert!(
            !resolve_client(
                &AppType::ClaudeDesktop,
                desktop_probe(root.path(), root.path()),
                &[],
                &mut cache
            )
            .automatic
        );
        assert!(
            !resolve_client(
                &AppType::Claude,
                desktop_probe(root.path(), &root.path().join("gateway")),
                &[],
                &mut cache
            )
            .automatic
        );
    }
    #[test]
    fn changed_desktop_gateway_pair_is_not_merged_with_another_environment() {
        let root = tempfile::tempdir().unwrap();
        let normal = root.path().join("Claude");
        let mut input = desktop_probe(&normal, &root.path().join("first-3p"));
        input.matches.push(Engine {
            directory: normal.to_string_lossy().into_owned(),
            second_directory: Some(root.path().join("second-3p").to_string_lossy().into_owned()),
        });
        input.engines = 2;
        let mut cache = None;
        let found = resolve_client(&AppType::ClaudeDesktop, input, &[], &mut cache);
        assert!(!found.automatic);
        assert_eq!(found.directories.len(), 2);
        assert!(cache.is_none());
    }
    #[test]
    fn managed_route_or_startup_override_invalidates_previous_runtime_evidence() {
        let root = tempfile::tempdir().unwrap();
        let mut cache = None;
        assert!(resolve_client(&AppType::Claude, probe(&[root.path()]), &[], &mut cache).automatic);
        let mut blocked = probe(&[root.path()]);
        blocked.blocked = Some("settings-override".into());
        assert!(!resolve_client(&AppType::Claude, blocked, &[], &mut cache).automatic);
        assert!(cache.is_none());
        let mut managed = desktop_probe(root.path(), &root.path().join("gateway"));
        managed.blocked = Some("managed-route".into());
        let found = resolve_client(&AppType::ClaudeDesktop, managed, &[], &mut cache);
        assert!(!found.automatic);
        assert!(found.notice.unwrap().contains("管理员"));
    }
}
