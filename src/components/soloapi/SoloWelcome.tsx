import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  ArrowRight,
  Check,
  CheckCircle2,
  Download,
  ExternalLink,
  Loader2,
  RefreshCw,
  ShieldCheck,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { relayApi, type RelayRow, type TierInfo } from "@/lib/api/relay";
import { settingsApi } from "@/lib/api/settings";
import { useQueryClient } from "@tanstack/react-query";
import { cn } from "@/lib/utils";
import "./soloapi.css";
import { ConfigLocationPanel } from "./ConfigLocationPanel";
import {
  groupCategories,
  modelsInCategory,
  type GroupCategory,
} from "./groupCategories";

const SITE = "https://api.soloapi.cc";
const targets = [
  {
    id: "codex",
    name: "GPT / Codex",
    sub: "ChatGPT 桌面端 · 推荐新手",
    glyph: "✳",
  },
  {
    id: "claude-desktop",
    name: "Claude Desktop 桌面版",
    sub: "Claude 桌面应用 · 专用桌面配置",
    glyph: "✺",
  },
  {
    id: "claude",
    name: "Claude Code 命令行版",
    sub: "终端与编辑器 · 独立的 Code 配置",
    glyph: ">_",
  },
  {
    id: "workbuddy",
    name: "WorkBuddy",
    sub: "腾讯桌面助手 · 自动定位配置",
    glyph: "W",
  },
  {
    id: "dsh",
    name: "DeepSeek Harness",
    sub: "官方 DSH 桌面版 · 自动定位配置",
    glyph: "D",
  },
] as const;
type Target = (typeof targets)[number]["id"];
const additional = (target: Target) =>
  target === "workbuddy" || target === "dsh";
const catalogApp = (target: Target) =>
  additional(target)
    ? ("codex" as const)
    : (target as "codex" | "claude" | "claude-desktop");
const listForTarget = (target: Target): Promise<RelayRow[]> =>
  additional(target)
    ? invoke("soloapi_desktop_groups")
    : relayApi.listRelays(target);

interface Readiness {
  installed: boolean;
  running: boolean;
  canConfigure: boolean;
  message: string;
  downloadUrl: string;
}
interface Probe {
  success: boolean;
  message: string;
  model: string;
}

function errorText(error: unknown) {
  const value =
    typeof error === "string"
      ? error
      : error && typeof error === "object" && "message" in error
        ? String(error.message)
        : "操作未完成，请重试。";
  return value.replace(/sk-[a-zA-Z0-9_-]+/g, "[密钥已隐藏]");
}

export function SoloWelcome() {
  const cache = useQueryClient();
  const [app, setApp] = useState<Target>("codex");
  const [ready, setReady] = useState<Readiness | null>(null);
  const [readinessError, setReadinessError] = useState("");
  const [rows, setRows] = useState<RelayRow[]>([]);
  const [selected, setSelected] = useState("");
  const [category, setCategory] = useState<GroupCategory | "">("");
  const [model, setModel] = useState("");
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  const [probe, setProbe] = useState<Probe | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [restoreArmed, setRestoreArmed] = useState(false);
  const [notice, setNotice] = useState("");
  const [locationToken, setLocationToken] = useState("");
  const [writtenFiles, setWrittenFiles] = useState<string[]>([]);
  const [pathRevision, setPathRevision] = useState(0);
  const tiers = rows.flatMap((row) => row.tiers);
  const tier = tiers.find((item) => item.providerId === selected);
  const visibleTiers = category
    ? tiers.filter((tier) => modelsInCategory(tier, category).length > 0)
    : [];
  const visibleModels =
    tier && category ? modelsInCategory(tier, category) : [];
  useEffect(() => {
    const available = groupCategories.filter((c) =>
      tiers.some((t) => modelsInCategory(t, c.id).length > 0),
    );
    if (!category && available.length === 1) setCategory(available[0].id);
    if (category && !available.some((c) => c.id === category)) {
      setCategory("");
      setSelected("");
      setModel("");
    }
  }, [rows, category]);

  const loadRows = useCallback(async (target: Target) => {
    const result = (await listForTarget(target)).filter(
      (row) => row.siteOrigin === SITE,
    );
    setRows(result);
    return result;
  }, []);

  useEffect(() => {
    let cancelled = false;
    setNotice("");
    setLocationToken("");
    setWrittenFiles([]);
    setRestoreArmed(false);
    setReady(null);
    setReadinessError("");
    setRows([]);
    setCategory("");
    setSelected("");
    setModel("");
    setSaved(false);
    setProbe(null);
    setConfirmed(false);
    setError("");
    Promise.allSettled([
      invoke<Readiness>("soloapi_preflight", { app }),
      listForTarget(app),
    ])
      .then(([readiness, accounts]) => {
        if (!cancelled) {
          const failures: string[] = [];
          if (readiness.status === "fulfilled") {
            setReady(readiness.value);
          } else {
            setReadinessError(errorText(readiness.reason));
            failures.push(errorText(readiness.reason));
          }
          if (accounts.status === "fulfilled") {
            setRows(accounts.value.filter((row) => row.siteOrigin === SITE));
          } else {
            failures.push(errorText(accounts.reason));
          }
          setError(failures.join("；"));
        }
      })
      .catch((error) => {
        if (!cancelled) setError(errorText(error));
      });
    return () => {
      cancelled = true;
    };
  }, [app]);

  const run = async (label: string, action: () => Promise<void>) => {
    setBusy(label);
    setError("");
    try {
      await action();
    } catch (error) {
      setError(errorText(error));
    } finally {
      setBusy("");
    }
  };
  const checkReady = async () => {
    setReady(null);
    setReadinessError("");
    try {
      const checked = await invoke<Readiness>("soloapi_preflight", { app });
      setReady(checked);
      return checked;
    } catch (error) {
      setReadinessError(errorText(error));
      throw error;
    }
  };
  const inspect = () =>
    run("正在检测", async () => {
      await checkReady();
    });
  const connect = () =>
    run("请在弹出的 SoloAPI 页面完成注册或登录", async () => {
      const result = await relayApi.importSite(SITE);
      await relayApi.refresh(result.relayId, catalogApp(app));
      await loadRows(app);
      await cache.invalidateQueries();
    });
  const refresh = () =>
    run("正在获取可用分组", async () => {
      const accounts = await loadRows(app);
      const failures: string[] = [];
      for (const row of accounts) {
        try {
          await relayApi.refresh(row.id, catalogApp(app));
        } catch (error) {
          failures.push(errorText(error));
        }
      }
      await loadRows(app);
      if (failures.length) throw failures.join("；");
    });
  const chooseTier = (tier: TierInfo | undefined) => {
    setSelected(tier?.providerId ?? "");
    setModel(
      tier && category
        ? modelsInCategory(tier, category).includes(tier.model)
          ? tier.model
          : (modelsInCategory(tier, category)[0] ?? "")
        : "",
    );
    setSaved(false);
    setProbe(null);
    setConfirmed(false);
  };
  const activate = () =>
    run("正在检查并保存配置", async () => {
      setSaved(false);
      setProbe(null);
      setConfirmed(false);
      const checked = await checkReady();
      if (!checked.canConfigure) throw checked.message;
      if (!locationToken) throw "请先确认配置文件位置";
      const result = await invoke<{ status: string; writtenFiles: string[] }>(
        "soloapi_connect_client",
        {
          app,
          providerId: selected,
          model: model || null,
          locationToken,
          ...(additional(app) ? { sourceApp: tier?.appId } : {}),
        },
      ).catch((error) => {
        setLocationToken("");
        setPathRevision((value) => value + 1);
        throw error;
      });
      if (result.status !== "switched")
        throw "尚未应用配置，请完全退出软件后重新检测。";
      setSaved(true);
      setWrittenFiles(result.writtenFiles ?? []);
      await loadRows(app);
      await cache.invalidateQueries();
    });
  const verify = () =>
    run("正在进行一次简短的真实调用", async () => {
      setProbe(null);
      setConfirmed(false);
      setProbe(
        await invoke<Probe>("soloapi_verify", {
          app,
          providerId: selected,
          locationToken,
          model,
        }),
      );
    });
  const restore = () =>
    run("正在恢复首次接入前的配置", async () => {
      setNotice(
        await invoke<string>("soloapi_restore", { app, locationToken }),
      );
      setLocationToken("");
      setPathRevision((value) => value + 1);
      setSaved(false);
      setProbe(null);
      setConfirmed(false);
      setRestoreArmed(false);
      await cache.invalidateQueries();
    });
  const openClient = () =>
    run("正在打开软件", async () => {
      await invoke("soloapi_open_client", { app, locationToken });
      setNotice(
        app === "claude"
          ? "已请求打开 Claude Code，请在新对话发送“你好”验证接入。"
          : "已请求打开目标软件，请新建对话发送“你好”。",
      );
      await checkReady();
    });
  const step = confirmed
    ? 5
    : saved
      ? 4
      : !ready?.installed
        ? 0
        : !ready.canConfigure
          ? 1
          : !locationToken
            ? 2
            : 3;

  return (
    <div
      className="solo-welcome"
      onClick={(event) => {
        const link = (event.target as HTMLElement).closest("a[href]");
        if (link) {
          event.preventDefault();
          void run("正在打开页面", () =>
            settingsApi.openExternal(link.getAttribute("href")!),
          );
        }
      }}
    >
      <div className="solo-eyebrow">
        <span className="solo-dot" /> SOLOAPI CONNECT{" "}
        <span className="solo-version">Windows 预览版</span>
      </div>
      <div className="solo-heading">
        <div>
          <h1>从这里，开始你的 AI 工作。</h1>
          <p>选好软件，登录 SoloAPI。密钥、模型和配置交给我们。</p>
        </div>
        <a
          href="https://soloapi.cc/docs/"
          target="_blank"
          rel="noopener noreferrer"
        >
          接入教程 <ExternalLink size={14} />
        </a>
      </div>
      <div className="solo-progress" aria-label="接入进度">
        {["检查安装", "自动定位", "完全退出", "导入配置", "打开使用"].map(
          (title, index) => (
            <div
              key={title}
              className={cn("solo-step", step >= index && "active")}
            >
              <span>
                {step > index ? <Check size={14} /> : `0${index + 1}`}
              </span>
              {title}
            </div>
          ),
        )}
      </div>
      <div className="solo-targets" role="group" aria-label="选择接入软件">
        {targets.map((target) => (
          <button
            key={target.id}
            className={cn("solo-target", app === target.id && "selected")}
            disabled={!!busy}
            onClick={() => setApp(target.id)}
            aria-pressed={app === target.id}
          >
            <span className="solo-glyph">{target.glyph}</span>
            <strong>{target.name}</strong>
            <small>{target.sub}</small>
            <span className="solo-radio">
              {app === target.id && <Check size={12} />}
            </span>
          </button>
        ))}
      </div>
      <div className="solo-layout">
        <div className="solo-workflow">
          <section className="solo-panel">
            <div className="solo-panel-title">
              <span>01</span>
              <h2>检查软件安装与运行状态</h2>
              <Button
                variant="ghost"
                size="sm"
                disabled={!!busy}
                onClick={inspect}
              >
                <RefreshCw size={14} className="mr-2" />
                重新检测
              </Button>
            </div>
            <div className={cn("solo-state", ready?.canConfigure && "ok")}>
              <ShieldCheck size={20} />
              <p>
                {ready?.message ??
                  (readinessError
                    ? "无法确认软件状态，请点击重新检测。"
                    : "正在检查软件安装与后台进程…")}
              </p>
            </div>
            {ready && !ready.installed && (
              <a
                className="solo-link-button"
                href={ready.downloadUrl}
                target="_blank"
                rel="noopener noreferrer"
              >
                <Download size={16} />
                前往官方安装页面
                <ArrowRight size={16} />
              </a>
            )}
            {app === "claude" && (
              <p className="solo-hint">
                按官方页面安装 Claude
                Code。点击下面的自动识别按钮即可打开，终端由助手准备；识别完成后保存工作并退出相关会话，无需输入配置命令。
              </p>
            )}
            {app === "claude-desktop" && (
              <p className="solo-hint">
                此选项配置 Claude Desktop 桌面应用，与 Claude Code
                命令行版分开保存。请使用支持第三方网关的桌面版本。不同版本的
                Chat、Code、Cowork
                功能范围可能不同，最后需要在实际使用的页面发一条消息确认。
              </p>
            )}
          </section>
          <ConfigLocationPanel
            key={`${app}-${pathRevision}`}
            app={app}
            canConfirm={!!ready?.canConfigure}
            busy={!!busy}
            token={locationToken}
            checkedFiles={writtenFiles}
            onBusy={setBusy}
            onReadiness={setReady}
            onConfirmed={(token) => {
              setLocationToken(token);
              setSaved(false);
              setProbe(null);
              setConfirmed(false);
              setWrittenFiles([]);
            }}
          />
          <section className="solo-panel">
            <div className="solo-panel-title">
              <span>04</span>
              <h2>连接你的 SoloAPI 账户</h2>
              {rows.length > 0 && (
                <CheckCircle2 size={18} className="text-emerald-600" />
              )}
            </div>
            <p className="solo-hint">
              注册、登录和充值都在 SoloAPI
              完成。登录后自动准备可用分组的密钥；已存在的密钥会复用。
            </p>
            <div className="solo-actions">
              <Button disabled={!!busy} onClick={connect}>
                {rows.length ? "登录其他账户 / 重新登录" : "注册或登录 SoloAPI"}
                <ArrowRight size={15} className="ml-2" />
              </Button>
              {rows.length > 0 && (
                <Button variant="outline" disabled={!!busy} onClick={refresh}>
                  刷新分组
                </Button>
              )}
              <a
                href={`${SITE}/purchase`}
                target="_blank"
                rel="noopener noreferrer"
              >
                充值 / 查看套餐 ↗
              </a>
            </div>
            {rows.length > 0 && (
              <div className="solo-account">
                {rows.map((row) => (
                  <span key={row.id}>{row.accountLabel || row.siteName}</span>
                ))}
              </div>
            )}
            {rows.length > 0 && tiers.length === 0 && (
              <p className="solo-notice">
                当前没有此软件可用的分组。请检查站点余额、套餐和模型权限，然后刷新。不要重复创建密钥。
              </p>
            )}
          </section>
          <section className="solo-panel">
            <div className="solo-panel-title">
              <span>04</span>
              <h2>选择分组，一键接入</h2>
            </div>
            {(app === "claude" || app === "claude-desktop") && (
              <p className="solo-hint">
                所有 Claude 分组都可导入 Claude Desktop 和 Claude Code。
                两端共用分组密钥，分别保存配置；选择这里的目标软件后接入即可。
              </p>
            )}
            <div className="solo-categories" aria-label="模型大类">
              {groupCategories.map((c) => {
                const count = tiers.filter(
                  (t) => modelsInCategory(t, c.id).length > 0,
                ).length;
                return (
                  <button
                    type="button"
                    key={c.id}
                    aria-pressed={category === c.id}
                    disabled={!!busy || count === 0}
                    onClick={() => {
                      setCategory(c.id);
                      setSelected("");
                      setModel("");
                      setSaved(false);
                      setProbe(null);
                      setConfirmed(false);
                    }}
                  >
                    <strong>{c.name}</strong>
                    <small>
                      {count ? `${count} 个可选分组` : "暂无兼容分组"}
                    </small>
                  </button>
                );
              })}
            </div>
            {!category && tiers.length > 0 && (
              <p className="solo-hint">
                先选模型大类，再选择该类的小分组和模型。
              </p>
            )}
            <div className="solo-fields">
              <label>
                可用分组
                <select
                  aria-label="可用分组"
                  disabled={!!busy || !visibleTiers.length}
                  value={selected}
                  onChange={(event) =>
                    chooseTier(
                      tiers.find(
                        (tier) => tier.providerId === event.target.value,
                      ),
                    )
                  }
                >
                  <option value="">
                    {!tiers.length
                      ? "登录后自动获取"
                      : !category
                        ? "请先选择模型大类"
                        : "选择你要使用的小分组"}
                  </option>
                  {visibleTiers.map((tier) => (
                    <option key={tier.providerId} value={tier.providerId}>
                      {tier.displayName || tier.groupName}
                      {tier.rateMultiplier !== null
                        ? ` · ${tier.rateMultiplier}×`
                        : ""}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                模型
                <select
                  aria-label="模型"
                  disabled={
                    !!busy || !tier || (app !== "codex" && !additional(app))
                  }
                  value={model}
                  onChange={(event) => {
                    setModel(event.target.value);
                    setSaved(false);
                    setProbe(null);
                    setConfirmed(false);
                  }}
                >
                  <option value="">跟随分组可用模型</option>
                  {visibleModels.map((model) => (
                    <option key={model}>{model}</option>
                  ))}
                </select>
              </label>
            </div>
            <p className="solo-hint">
              请先保存工作并完全退出目标软件。配置前会再次检查后台进程，并保留原配置备份；检查未通过时不会强行写入。
            </p>
            <Button
              className="solo-primary"
              disabled={
                !!busy ||
                !tier ||
                !model ||
                !ready?.canConfigure ||
                !locationToken
              }
              onClick={activate}
            >
              {saved ? (
                <CheckCircle2 size={17} className="mr-2" />
              ) : (
                <ShieldCheck size={17} className="mr-2" />
              )}
              {saved ? "配置已保存 · 可重新应用" : "安全检查并一键接入"}
            </Button>
            {writtenFiles.length > 0 && (
              <div className="solo-location-files">
                <p>导入完成，已重新读取检查以下文件：</p>
                {writtenFiles.map((path) => (
                  <code key={path}>{path}</code>
                ))}
              </div>
            )}
          </section>
          <section className={cn("solo-panel", !saved && "solo-muted")}>
            <div className="solo-panel-title">
              <span>05</span>
              <h2>打开软件，开始使用</h2>
              {confirmed && (
                <CheckCircle2 size={18} className="text-emerald-600" />
              )}
            </div>
            <p className="solo-hint">
              配置完成后即可打开客户端。也可发送简短测试，检查
              Key、分组和模型；此操作会产生少量 API 用量。
            </p>
            <Button
              variant="outline"
              disabled={!!busy || !saved}
              onClick={verify}
            >
              发送测试消息
            </Button>
            {probe && (
              <div
                role="status"
                className={cn("solo-state mt-4", probe.success && "ok")}
              >
                <p>{probe.message}</p>
              </div>
            )}
            {saved && (
              <div className="solo-final">
                <p>
                  重新打开{" "}
                  <strong>{targets.find((t) => t.id === app)?.name}</strong>
                  ，新建对话并发送“你好”。
                  {app === "codex" &&
                    "首次接入会自动准备 API 登录配置；若仍出现登录页，请先检查软件版本，并按本站教程排查。"}
                </p>
                <Button
                  variant="outline"
                  disabled={!!busy}
                  onClick={openClient}
                >
                  打开目标软件
                </Button>
                <label>
                  <input
                    type="checkbox"
                    checked={confirmed}
                    onChange={(event) => setConfirmed(event.target.checked)}
                  />
                  我已在目标软件收到回复
                </label>
              </div>
            )}
            {confirmed && (
              <p className="solo-complete">
                接入完成。以后打开软件就能继续使用。
              </p>
            )}
          </section>
        </div>
        <aside className="solo-aside">
          <div className="solo-side-mark">
            S<span>↗</span>
          </div>
          <h3>
            少一点配置，
            <br />
            多一点开始。
          </h3>
          <p>
            你只需要一个 SoloAPI 账户。无需自己寻找配置文件，也不用记接口地址。
          </p>
          <div className="solo-side-divider" />
          <h4>已有配置也能放心接入</h4>
          <p>
            写入前检查运行状态，保留备份。需要恢复时，可使用下面的“恢复原配置”。
          </p>
          <h4>卡在哪一步了？</h4>
          <p>保留错误提示，联系 SoloAPI 客服。不要发送完整 API Key。</p>
          <a
            href="https://soloapi.cc/docs/"
            target="_blank"
            rel="noopener noreferrer"
          >
            查看图文教程 ↗
          </a>
          <span className="solo-support">交流 QQ 群 · 563378586</span>
        </aside>
      </div>
      <div className="solo-recovery">
        <button
          disabled={!!busy || !locationToken}
          onClick={() => setRestoreArmed(!restoreArmed)}
        >
          恢复原配置
        </button>
        {restoreArmed && (
          <div>
            <p>
              将所选软件恢复到首次接入前，包括当时的模型和登录配置。请先完全退出目标软件；恢复前也会加密备份当前状态。
            </p>
            <Button variant="outline" disabled={!!busy} onClick={restore}>
              确认恢复首次接入前配置
            </Button>
          </div>
        )}
        {notice && <p role="status">{notice}</p>}
      </div>
      {(busy || error) && (
        <div
          className={cn("solo-feedback", error && "error")}
          role={error ? "alert" : "status"}
        >
          {busy && <Loader2 size={16} className="animate-spin" />}
          {error || busy}
        </div>
      )}
      <footer className="solo-footer">
        <span>SoloAPI 专用接入客户端</span>
        <span>基于 LoongPort · CC Switch 开源能力</span>
      </footer>
    </div>
  );
}
