import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { Button } from "@/components/ui/button";

interface Choice {
  directories: string[];
  files: { path: string; exists: boolean }[];
  source: string;
  needsClientCheck: boolean;
  automatic?: boolean;
}
interface Locations {
  choices: Choice[];
  recommended: number | null;
  notice: string;
  automaticScan?: boolean;
}
interface Readiness {
  installed: boolean;
  running: boolean;
  canConfigure: boolean;
  message: string;
  downloadUrl: string;
}

export function ConfigLocationPanel({
  app,
  canConfirm,
  busy,
  token,
  checkedFiles,
  onConfirmed,
  onBusy,
  onReadiness,
}: {
  app: string;
  canConfirm: boolean;
  busy: boolean;
  token: string;
  checkedFiles: string[];
  onConfirmed: (token: string) => void;
  onBusy: (label: string) => void;
  onReadiness?: (ready: Readiness) => void;
}) {
  const [locations, setLocations] = useState<Locations | null>(null);
  const [selection, setSelection] = useState("");
  const [verified, setVerified] = useState(false);
  const [error, setError] = useState("");
  const [scanError, setScanError] = useState("");
  const [manualDirectories, setManualDirectories] = useState<string[]>([]);
  const [advanced, setAdvanced] = useState(false);
  const automatic = (locations?.automaticScan ?? true) && !advanced;
  const isAdditional = app === "workbuddy" || app === "dsh";
  const label =
    app === "workbuddy"
      ? "WorkBuddy"
      : app === "dsh"
        ? "官方 DSH 桌面版"
        : app === "codex"
          ? "Codex"
          : app === "claude-desktop"
            ? "Claude 桌面版"
            : "Claude Code";
  const automaticAttempt = useRef("");
  const pendingConfirmation = useRef(false);
  const callbacks = useRef({ onConfirmed, onBusy, onReadiness, token });
  callbacks.current = { onConfirmed, onBusy, onReadiness, token };
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  const chosen =
    selection === "" ? undefined : locations?.choices[Number(selection)];
  const needsCheck =
    !!chosen &&
    (chosen.needsClientCheck || (locations?.choices.length ?? 0) > 1);
  const accept = (result: Locations) => {
    setLocations(result);
    setSelection(result.recommended === null ? "" : String(result.recommended));
    setVerified(false);
    setError("");
    setScanError("");
    onConfirmed("");
  };
  useEffect(() => {
    let active = true;
    void invoke<Locations>("soloapi_config_locations", { app }).then(
      (result) => {
        if (active) accept(result);
      },
      (error) => {
        if (active) setScanError(String(error));
      },
    );
    return () => {
      active = false;
    };
    // The panel is keyed by the target client; parent callbacks are intentionally excluded.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [app]);
  useEffect(() => {
    if (!automatic) return;
    let active = true;
    let pending = false;
    const timer = setInterval(() => {
      if (pending || pendingConfirmation.current) return;
      pending = true;
      void Promise.all([
        invoke<Locations>("soloapi_config_locations", { app }),
        invoke<Readiness>("soloapi_preflight", { app }),
      ])
        .then(([found, readiness]) => {
          if (!active) return;
          setScanError("");
          callbacks.current.onReadiness?.(readiness);
          setLocations((previous) =>
            JSON.stringify(previous) === JSON.stringify(found)
              ? previous
              : found,
          );
          setSelection(
            found.recommended === null ? "" : String(found.recommended),
          );
          const next =
            found.recommended === null
              ? undefined
              : found.choices[found.recommended];
          if (
            callbacks.current.token &&
            (!next?.automatic ||
              JSON.stringify(next.directories) !==
                JSON.stringify(chosen?.directories))
          )
            callbacks.current.onConfirmed("");
        })
        .catch((error) => {
          if (active) setScanError(String(error));
        })
        .finally(() => {
          pending = false;
        });
    }, 4000);
    return () => {
      active = false;
      clearInterval(timer);
    };
    // Callback and token refs avoid restarting the read-only watcher on every render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [automatic, app, chosen?.directories.join("|")]);
  useEffect(() => {
    if (
      !automatic ||
      !chosen?.automatic ||
      !canConfirm ||
      token ||
      busy ||
      pendingConfirmation.current
    )
      return;
    const identity = JSON.stringify(chosen.directories);
    if (automaticAttempt.current === identity) return;
    automaticAttempt.current = identity;
    pendingConfirmation.current = true;
    onBusy("正在自动核实配置位置与写入权限");
    void invoke<string>("soloapi_confirm_config_location", {
      app,
      directories: chosen.directories,
      clientVerified: false,
    })
      .then((value) => {
        if (mounted.current) {
          setError("");
          callbacks.current.onConfirmed(value);
        }
      })
      .catch((error) => {
        if (mounted.current) setError(String(error));
      })
      .finally(() => {
        pendingConfirmation.current = false;
        if (mounted.current) callbacks.current.onBusy("");
      });
    // The native boundary rechecks installation, process exit, and captured path evidence.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [automatic, chosen, canConfirm, token, busy, app]);
  const action = async (label: string, work: () => Promise<void>) => {
    onBusy(label);
    setError("");
    try {
      await work();
    } catch (error) {
      setError(String(error));
      onConfirmed("");
    } finally {
      onBusy("");
    }
  };
  const browse = (index: number) =>
    action("正在选择配置位置", async () => {
      const desktop = app === "claude-desktop";
      const picked = await open({
        directory: desktop,
        multiple: false,
        title: desktop
          ? index === 0
            ? "选择 Claude 桌面配置目录"
            : "选择 Claude-3p 网关目录"
          : "选择客户端正在使用的全局配置文件",
        defaultPath: chosen?.files[index]?.path,
        ...(desktop
          ? {}
          : {
              filters: [
                {
                  name: app === "codex" ? "config.toml" : "settings.json",
                  extensions: [app === "codex" ? "toml" : "json"],
                },
              ],
            }),
      });
      if (typeof picked !== "string") return;
      const inputs = desktop
        ? [
            ...(chosen?.directories ??
              locations?.choices[0]?.directories ??
              manualDirectories),
          ]
        : [picked];
      if (desktop) inputs[index] = picked;
      if (desktop) {
        setManualDirectories(inputs);
        if (!inputs[0] || !inputs[1]) {
          setError("请继续选择另一个桌面配置目录，再核对两处位置。");
          return;
        }
      }
      accept(
        await invoke<Locations>("soloapi_config_locations", {
          app,
          manual: inputs,
        }),
      );
    });
  return (
    <section className="solo-panel">
      <div className="solo-panel-title">
        <span>02 / 03</span>
        <h2>{automatic ? "自动定位与退出检查" : "确认配置文件位置"}</h2>
      </div>
      <p className="solo-hint">
        {locations?.notice ??
          (error
            ? "自动定位尚未完成，请重新识别或联系支持，无需自己查找文件。"
            : "正在自动定位配置文件…")}
      </p>
      {automatic && (
        <>
          {chosen?.automatic && (
            <div
              className="solo-location-files"
              aria-label="自动识别的配置文件"
            >
              {(app === "claude-desktop"
                ? chosen.files.slice(2, 3)
                : chosen.files.slice(0, 1)
              ).map((file) => (
                <div key={file.path}>
                  <code>{file.path}</code>
                  <small>来自{label}实际运行环境，无需手动选择</small>
                </div>
              ))}
            </div>
          )}
          {token ? (
            <p className="solo-notice">自动定位已完成，可以继续接入。</p>
          ) : (
            <p className="solo-hint">
              助手会自动跟踪识别结果。识别完成并退出{label}后，会自动核实位置。
            </p>
          )}
          {!chosen?.automatic && (
            <Button
              variant="outline"
              disabled={busy}
              onClick={() =>
                void action(`正在打开${label}以自动识别`, async () => {
                  automaticAttempt.current = "";
                  await invoke("soloapi_open_client_for_detection", { app });
                })
              }
            >
              打开 {label} 并自动识别
            </Button>
          )}
          <Button
            variant="ghost"
            disabled={busy}
            onClick={() =>
              void action("正在自动定位配置", async () => {
                automaticAttempt.current = "";
                accept(
                  await invoke<Locations>("soloapi_config_locations", { app }),
                );
                const checked = await invoke<Readiness>("soloapi_preflight", {
                  app,
                });
                onReadiness?.(checked);
              })
            }
          >
            重新自动识别
          </Button>
          {!isAdditional && (
            <Button
              variant="ghost"
              disabled={busy}
              onClick={() => {
                setAdvanced(true);
                onConfirmed("");
              }}
            >
              高级：查看其他位置
            </Button>
          )}
        </>
      )}
      {!automatic && locations && (
        <>
          <label className="solo-location-select">
            配置位置
            <select
              aria-label="配置位置"
              value={selection}
              disabled={busy}
              onChange={(event) => {
                setSelection(event.target.value);
                setVerified(false);
                onConfirmed("");
                setError("");
              }}
            >
              <option value="">请选择客户端实际使用的位置</option>
              {locations.choices.map((item, index) => (
                <option key={item.directories.join("|")} value={index}>
                  {item.source}：{item.directories[0]}
                </option>
              ))}
            </select>
          </label>
          {chosen && (
            <div className="solo-location-files" aria-label="将使用的配置文件">
              {chosen.files.map((file) => (
                <div key={file.path}>
                  <code>{file.path}</code>
                  <small>
                    {file.exists || checkedFiles.includes(file.path)
                      ? "已存在"
                      : "尚不存在，导入时按需创建"}
                  </small>
                </div>
              ))}
            </div>
          )}
          {needsCheck && (
            <label className="solo-location-confirm">
              <input
                type="checkbox"
                checked={verified}
                disabled={busy}
                onChange={(event) => setVerified(event.target.checked)}
              />
              我已核对，这是客户端实际使用的全局配置位置
            </label>
          )}
          <div className="solo-actions">
            <Button
              variant="outline"
              disabled={
                busy || !chosen || !canConfirm || (needsCheck && !verified)
              }
              onClick={() =>
                void action("正在确认位置与写入权限", async () => {
                  const value = await invoke<string>(
                    "soloapi_confirm_config_location",
                    {
                      app,
                      directories: chosen!.directories,
                      clientVerified: verified,
                    },
                  );
                  onConfirmed(value);
                })
              }
            >
              {token ? "位置已确认 · 可重新核对" : "确认使用此位置"}
            </Button>
          </div>
        </>
      )}
      {!automatic && (
        <>
          <Button
            variant="ghost"
            disabled={busy}
            onClick={() => void browse(0)}
          >
            {app === "claude-desktop" ? "选择桌面目录" : "手动定位配置文件"}
          </Button>
          {app === "claude-desktop" && (
            <Button
              variant="ghost"
              disabled={busy}
              onClick={() => void browse(1)}
            >
              选择网关目录
            </Button>
          )}
          <Button
            variant="ghost"
            disabled={busy}
            onClick={() =>
              void action("正在重新定位配置", async () =>
                accept(
                  await invoke<Locations>("soloapi_config_locations", { app }),
                ),
              )
            }
          >
            重新检测位置
          </Button>
          {advanced && (
            <Button
              variant="ghost"
              disabled={busy}
              onClick={() =>
                void action("正在返回自动识别", async () => {
                  automaticAttempt.current = "";
                  accept(
                    await invoke<Locations>("soloapi_config_locations", {
                      app,
                    }),
                  );
                  setAdvanced(false);
                })
              }
            >
              返回自动识别
            </Button>
          )}
          {!canConfirm && (
            <p className="solo-hint">
              请先完成安装并完全退出客户端，再确认位置。
            </p>
          )}
          {token && (
            <p className="solo-notice">
              位置已确认，导入前会再次核对。备份和恢复也使用这里的文件。
            </p>
          )}
        </>
      )}
      {(error || scanError) && (
        <p role="alert" className="solo-notice">
          {error || scanError}
        </p>
      )}
    </section>
  );
}
