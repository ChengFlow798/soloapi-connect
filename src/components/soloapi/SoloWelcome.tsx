import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  ArrowRight,
  Check,
  ExternalLink,
  Loader2,
  RefreshCw,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { relayApi } from "@/lib/api/relay";
import { settingsApi } from "@/lib/api/settings";
import { cn } from "@/lib/utils";
import { ConfigLocationPanel } from "./ConfigLocationPanel";
import { AccountWallet } from "./AccountWallet";
import { SoloUpdater } from "./SoloUpdater";
import susuanWordmark from "@/assets/susuan/wordmark-v1.png";
import { groupCategories, modelCategory } from "./groupCategories";
import "./soloapi.css";

const SITE = "https://susuantoken.com";
export const targets = [
  { id: "codex", name: "GPT / Codex", sub: "桌面工作与编程", glyph: "✳" },
  {
    id: "claude-desktop",
    name: "Claude Desktop 桌面版",
    sub: "Claude 桌面应用",
    glyph: "✺",
  },
  {
    id: "claude",
    name: "Claude Code 命令行版",
    sub: "终端与编辑器",
    glyph: ">_",
  },
  {
    id: "workbuddy",
    name: "WorkBuddy",
    sub: "导入分组完整模型列表",
    glyph: "W",
  },
  { id: "dsh", name: "DeepSeek Harness", sub: "官方 DSH 桌面版", glyph: "D" },
] as const;
type Target = (typeof targets)[number]["id"];
interface Readiness {
  installed: boolean;
  running: boolean;
  canConfigure: boolean;
  message: string;
  downloadUrl: string;
}
interface Group {
  id: number;
  name: string;
  platform: string;
  rateMultiplier: number;
  models: string[];
  targets: string[];
  modelCategories?: Record<string, string>;
  modelTargets?: Record<string, string[]>;
  issues?: string[];
}
interface Account {
  id: number;
  label: string;
  groups: Group[];
  error: string | null;
  categories?: { id: string; label: string }[];
  revision?: string | null;
  stale?: boolean;
}
interface Prepared {
  providerId: string;
  sourceApp: string;
  model: string;
  models: string[];
  keyCreated: boolean;
  modelCategories?: Record<string, string>;
  categories?: { id: string; label: string }[];
}
interface Connection {
  id: string;
  app: Target;
  account: string;
  group: string;
  model: string;
  modelCount: number;
  status: string;
  message: string;
  running: boolean | null;
}
function errorText(e: unknown) {
  return String(e instanceof Error ? e.message : e).replace(
    /sk-[a-zA-Z0-9_-]+/g,
    "[密钥已隐藏]",
  );
}

function TargetButtons({
  app,
  disabled,
  choose,
}: {
  app?: Target;
  disabled?: boolean;
  choose: (app: Target) => void;
}) {
  return (
    <div className="solo-targets" role="group" aria-label="选择接入软件">
      {targets.map((t) => (
        <button
          key={t.id}
          className={cn("solo-target", app === t.id && "selected")}
          disabled={disabled}
          onClick={() => choose(t.id)}
          aria-pressed={app === t.id}
        >
          <span className="solo-glyph">{t.glyph}</span>
          <strong>{t.name}</strong>
          <small>{t.sub}</small>
          <span className="solo-radio">
            {app === t.id && <Check size={12} />}
          </span>
        </button>
      ))}
    </div>
  );
}

export function SoloWelcome() {
  const [app, setApp] = useState<Target | null>(null);
  const [connections, setConnections] = useState<Connection[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const reload = useCallback(async () => {
    try {
      setConnections(await invoke<Connection[]>("soloapi_connections"));
      setError("");
    } catch (e) {
      setError(errorText(e));
    } finally {
      setLoaded(true);
    }
  }, []);
  useEffect(() => {
    void reload();
  }, [reload]);
  const open = async (id: string) => {
    setBusy(true);
    setError("");
    try {
      await invoke("soloapi_open_connection", { id });
      setNotice("已请求打开软件，无需再次配置。");
      await reload();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div
      className="solo-welcome"
      onClick={(event) => {
        const link = (event.target as HTMLElement).closest("a[href]");
        if (link) {
          event.preventDefault();
          void settingsApi
            .openExternal(link.getAttribute("href")!)
            .catch((e) => setError(errorText(e)));
        }
      }}
    >
      <div className="solo-eyebrow">
        <span className="solo-dot" />
        <img
          className="susuan-wordmark"
          src={susuanWordmark}
          alt="速算通"
        />{" "}
        <span className="solo-version">Windows 测试版</span>
        <SoloUpdater />
      </div>
      <div className="solo-heading">
        <div>
          <h1>{app ? "连接你的工作软件。" : "你的 AI 工作，从这里开始。"}</h1>
          <p>
            {app
              ? "选好软件和分组，地址与密钥由 Connect 配置。"
              : "已配置的软件直接打开。需要时，再更换分组或模型。"}
          </p>
        </div>
        <a href="https://susuantoken.com/connect">
          接入教程 <ExternalLink size={14} />
        </a>
      </div>
      <AccountWallet showLogin={!app} />
      {app ? (
        <ConnectionWizard
          key={app}
          app={app}
          choose={setApp}
          onBack={() => setApp(null)}
          onDone={async (message) => {
            setNotice(message);
            setApp(null);
            await reload();
          }}
        />
      ) : (
        <>
          <div className="solo-home-toolbar">
            <h2>已配置的软件</h2>
            <Button
              variant="outline"
              disabled={busy}
              onClick={() => void reload()}
            >
              <RefreshCw size={14} /> 刷新状态
            </Button>
          </div>
          {!loaded && <p className="solo-hint">正在读取已配置状态…</p>}
          <div className="solo-connections">
            {connections.map((c) => (
              <section className="solo-panel solo-connection" key={c.id}>
                <div className="solo-connection-title">
                  <h3>{targets.find((t) => t.id === c.app)?.name ?? c.app}</h3>
                  <span
                    className={cn(
                      "solo-status",
                      ["enabled", "modelsAdded"].includes(c.status) && "ok",
                    )}
                  >
                    {(
                      {
                        enabled: "配置已启用",
                        modelsAdded: "模型已添加",
                        changed: "配置已改变",
                        needsModelSync: "模型列表待同步",
                        unknown: "暂时无法确认",
                      } as Record<string, string>
                    )[c.status] ?? "暂时无法确认"}
                  </span>
                </div>
                <p className="solo-connection-group">{c.group}</p>
                <p className="solo-hint">
                  {c.account}
                  {c.account && " · "}
                  {!["enabled", "modelsAdded"].includes(c.status)
                    ? `记录模型 ${c.model} · 请重新核验模型列表`
                    : c.app === "workbuddy"
                      ? `${c.modelCount} 个模型，进入软件自行选择`
                      : `已核对 ${c.modelCount} 个模型 · 默认 ${c.model}`}
                </p>
                <p>{c.message}</p>
                <p className="solo-hint">
                  {c.running === null
                    ? "运行状态暂不可确认"
                    : c.running
                      ? "软件正在运行"
                      : "软件未运行"}
                </p>
                <div className="solo-actions">
                  <Button disabled={busy} onClick={() => void open(c.id)}>
                    打开使用 <ArrowRight size={14} />
                  </Button>
                  <Button
                    variant="outline"
                    disabled={busy}
                    onClick={() => setApp(c.app)}
                  >
                    同步模型 / 更换配置 / 恢复
                  </Button>
                </div>
              </section>
            ))}
          </div>
          {loaded && connections.length === 0 && (
            <p className="solo-notice">
              还没有已保存的接入记录。选择软件完成首次配置，之后会显示在这里。
            </p>
          )}
          <div className="solo-home-toolbar">
            <h2>添加软件</h2>
          </div>
          <TargetButtons choose={setApp} disabled={busy} />
        </>
      )}
      {notice && !app && (
        <p className="solo-notice" role="status">
          {notice}
        </p>
      )}
      {error && (
        <p className="solo-error" role="alert">
          {error}
        </p>
      )}
      <footer className="solo-footer">
        密钥保存在本机加密存储中。配置前自动备份，支持恢复。
      </footer>
    </div>
  );
}

function ConnectionWizard({
  app,
  choose,
  onBack,
  onDone,
}: {
  app: Target;
  choose: (app: Target) => void;
  onBack: () => void;
  onDone: (message: string) => Promise<void>;
}) {
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [ready, setReady] = useState<Readiness | null>(null);
  const [category, setCategory] = useState("");
  const [selected, setSelected] = useState("");
  const [prepared, setPrepared] = useState<Prepared | null>(null);
  const [model, setModel] = useState("");
  const [token, setToken] = useState("");
  const [revision, setRevision] = useState(0);
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");
  const [restoreArmed, setRestoreArmed] = useState(false);
  const categories = accounts[0]?.categories?.length
    ? accounts[0].categories.map((c) => ({ id: c.id, name: c.label }))
    : groupCategories;
  const stale = accounts.some((a) => a.stale);
  const categoryOf = (group: Pick<Group, "modelCategories">, id: string) =>
    group.modelCategories &&
    Object.prototype.hasOwnProperty.call(group.modelCategories, id)
      ? group.modelCategories[id]
      : modelCategory(id);
  const groups = accounts.flatMap((a) =>
    a.groups
      .filter((g) => g.targets.includes(app))
      .map((g) => ({
        ...g,
        models:
          g.modelTargets && Object.keys(g.modelTargets).length
            ? g.models.filter((id) => g.modelTargets?.[id]?.includes(app))
            : g.models,
        accountId: a.id,
        account: a.label,
        value: `${a.id}:${g.id}`,
      })),
  );
  const unknownGroupCount = groups.filter((g) => !g.models.length).length;
  const visible = groups.filter(
    (g) => !category || g.models.some((m) => categoryOf(g, m) === category),
  );
  const selectedGroup = groups.find((g) => g.value === selected);
  const visibleModels =
    prepared?.models.filter(
      (m) => !category || categoryOf(prepared!, m) === category,
    ) ?? [];
  const run = async (label: string, work: () => Promise<void>) => {
    setBusy(label);
    setError("");
    try {
      await work();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy("");
    }
  };
  const refresh = async () => {
    setSelected("");
    setPrepared(null);
    setModel("");
    const next = await invoke<Account[]>("soloapi_catalog");
    setAccounts(next);
    if (
      category &&
      next[0]?.categories?.length &&
      !next[0].categories.some((c) => c.id === category)
    ) {
      setCategory("");
      setError("原模型分类已调整，目录已刷新，请重新选择分组。");
    }
    window.dispatchEvent(new Event("soloapi-account-updated"));
  };
  useEffect(() => {
    let active = true;
    void Promise.allSettled([
      invoke<Readiness>("soloapi_preflight", { app }),
      invoke<Account[]>("soloapi_catalog"),
    ]).then(([r, a]) => {
      if (!active) return;
      if (r.status === "fulfilled") setReady(r.value);
      if (a.status === "fulfilled") setAccounts(a.value);
      setError(
        [r, a]
          .filter((v) => v.status === "rejected")
          .map((v) => errorText((v as PromiseRejectedResult).reason))
          .join("；"),
      );
    });
    return () => {
      active = false;
    };
  }, [app]);
  const selectGroup = (value: string) =>
    void run("正在读取所选分组模型", async () => {
      if (stale) throw "当前显示的是缓存目录，请联网刷新后配置";
      const previousModel = value === selected ? model : "";
      setSelected(value);
      setPrepared(null);
      setModel("");
      const g = groups.find((g) => g.value === value);
      if (!g) return;
      const result = await invoke<Prepared>("soloapi_prepare_group", {
        app,
        relayId: g.accountId,
        groupId: g.id,
      });
      const choices = result.models.filter(
        (m) => !category || categoryOf(result, m) === category,
      );
      setAccounts((rows) =>
        rows.map((a) =>
          a.id !== g.accountId
            ? a
            : {
                ...a,
                categories: result.categories?.length
                  ? result.categories
                  : a.categories,
                groups: a.groups.map((item) =>
                  item.id === g.id
                    ? {
                        ...item,
                        models: result.models,
                        modelCategories: result.modelCategories,
                      }
                    : item,
                ),
              },
        ),
      );
      if (category && !choices.length) {
        setSelected("");
        const name = categories.find((c) => c.id === category)?.name;
        throw "该分组当前没有 " + name + " 模型，已更新列表，请重新选择分组。";
      }
      setPrepared(result);
      setModel(
        choices.includes(previousModel)
          ? previousModel
          : choices.includes(result.model)
            ? result.model
            : (choices[0] ?? ""),
      );
    });
  const apply = () =>
    void run("正在备份并配置", async () => {
      const check = await invoke<Readiness>("soloapi_preflight", { app });
      setReady(check);
      if (!check.canConfigure) throw check.message;
      if (!token || !prepared || !model || !selectedGroup)
        throw "请完成位置识别并选择分组和模型";
      // Revalidate authorization and inventory immediately before the write;
      // reuse the same group's key, including after a previous list failure.
      const latest = await invoke<Prepared>("soloapi_prepare_group", {
        app,
        relayId: selectedGroup.accountId,
        groupId: selectedGroup.id,
      });
      setPrepared(latest);
      if (category && categoryOf(latest, model) !== category) {
        setPrepared(null);
        setModel("");
        throw "模型分类已更新，请刷新后重新选择；现有配置未修改";
      }
      if (!latest.models.includes(model)) {
        setModel(latest.model || latest.models[0] || "");
        throw "模型目录已更新，所选模型已不可用，请核对新模型后重试；现有配置未修改";
      }
      let result: { status: string; connectionId: string; modelCount?: number };
      try {
        result = await invoke("soloapi_connect_client", {
          app,
          providerId: latest.providerId,
          sourceApp: latest.sourceApp,
          model,
          locationToken: token,
        });
      } catch (e) {
        setToken("");
        setRevision((v) => v + 1);
        throw e;
      }
      if (result.status !== "switched" || !result.connectionId)
        throw "尚未确认配置完成，请保留提示并重试";
      let message =
        app === "workbuddy"
          ? "完整模型列表已添加。进入 WorkBuddy 选择需要的模型即可。"
          : `已写入并核对 ${result.modelCount ?? latest.models.length} 个模型。请打开软件新建对话验证接入。`;
      try {
        await invoke("soloapi_open_connection", { id: result.connectionId });
      } catch (e) {
        message += ` 配置已保留，启动暂未完成：${errorText(e)}`;
      }
      await onDone(message);
    });
  const restore = () =>
    void run("正在恢复原配置", async () => {
      await onDone(
        await invoke<string>("soloapi_restore", { app, locationToken: token }),
      );
    });
  return (
    <>
      <Button variant="ghost" disabled={!!busy} onClick={onBack}>
        ← 返回已配置软件
      </Button>
      <TargetButtons app={app} disabled={!!busy} choose={choose} />
      <div className="solo-layout">
        <div className="solo-workflow">
          <section className="solo-panel">
            <div className="solo-panel-title">
              <span>01</span>
              <h2>检查软件与配置位置</h2>
              <Button
                variant="ghost"
                disabled={!!busy}
                onClick={() =>
                  void run("正在检测", async () =>
                    setReady(await invoke("soloapi_preflight", { app })),
                  )
                }
              >
                重新检测
              </Button>
            </div>
            <p className={cn("solo-state", ready?.canConfigure && "ok")}>
              {ready?.message ?? "正在检查软件安装与后台进程…"}
            </p>
            {ready &&
              (!ready.installed ||
                (app === "claude" &&
                  !ready.canConfigure &&
                  ready.message.includes("完整模型菜单"))) && (
                <a className="solo-link-button" href={ready.downloadUrl}>
                  前往官方安装页面 <ExternalLink size={14} />
                </a>
              )}
            {app === "claude-desktop" && (
              <p className="solo-hint">
                使用支持第三方网关的 Claude Desktop。当前直连方式展示其接受的
                Claude 模型。
              </p>
            )}
          </section>
          <ConfigLocationPanel
            key={`${app}:${revision}`}
            app={app}
            canConfirm={!!ready?.canConfigure}
            busy={!!busy}
            token={token}
            checkedFiles={[]}
            onConfirmed={setToken}
            onBusy={setBusy}
            onReadiness={setReady}
          />
          <section className="solo-panel">
            <div className="solo-panel-title">
              <span>02</span>
              <h2>登录速算通</h2>
            </div>
            <p className="solo-hint">
              使用官网注册、充值的同一账号。只有选定分组时才申请或复用对应 Key。
            </p>
            <div className="solo-actions">
              <Button
                disabled={!!busy}
                onClick={() =>
                  void run("请在速算通页面完成登录", async () => {
                    await relayApi.importSite(SITE);
                    await refresh();
                  })
                }
              >
                {accounts.length ? "更换账号 / 重新登录" : "注册或登录速算通"}
              </Button>
              {accounts.length > 0 && (
                <Button
                  variant="ghost"
                  disabled={!!busy}
                  onClick={() =>
                    void run("正在退出登录", async () => {
                      await invoke("soloapi_logout");
                      setAccounts([]);
                      await refresh();
                    })
                  }
                >
                  退出登录
                </Button>
              )}
              <Button
                variant="outline"
                disabled={!!busy}
                onClick={() => void run("正在刷新分组", refresh)}
              >
                刷新分组
              </Button>
              <a href={`${SITE}/purchase`}>充值 / 查看套餐 ↗</a>
            </div>
            {accounts.map((a) => (
              <p className="solo-hint" key={a.id}>
                {a.label}
                {a.error && `：${errorText(a.error)}`}
              </p>
            ))}
          </section>
          <section className="solo-panel">
            <div className="solo-panel-title">
              <span>03</span>
              <h2>选择分组{app !== "workbuddy" && "和模型"}</h2>
            </div>
            <Button
              variant="ghost"
              disabled={!!busy}
              aria-pressed={!category}
              onClick={() => {
                setCategory("");
                setSelected("");
                setPrepared(null);
                setModel("");
              }}
            >
              全部可用分组
            </Button>
            <div className="solo-categories" aria-label="模型大类">
              {categories.map((c) => {
                const count = groups.filter((g) =>
                  g.models.some((m) => categoryOf(g, m) === c.id),
                ).length;
                return (
                  <button
                    key={c.id}
                    disabled={!!busy || !count}
                    aria-pressed={category === c.id}
                    onClick={() => {
                      setCategory(c.id);
                      setSelected("");
                      setPrepared(null);
                      setModel("");
                    }}
                  >
                    <strong>{c.name}</strong>
                    <small>
                      {count
                        ? `${count} 个分组可查看`
                        : unknownGroupCount
                          ? "暂无已确认分组"
                          : "暂无可选分组"}
                    </small>
                  </button>
                );
              })}
            </div>
            {unknownGroupCount > 0 && (
              <p className="solo-hint">
                {unknownGroupCount} 个分组尚未返回模型信息，暂不归入模型大类。
                可在“全部可用分组”中选择并读取模型后再确认。
              </p>
            )}
            <div className="solo-selects">
              <label>
                小分组
                <select
                  aria-label="小分组"
                  value={selected}
                  disabled={!!busy || stale || !visible.length}
                  onChange={(e) => selectGroup(e.target.value)}
                >
                  <option value="">选择分组</option>
                  {visible.map((g) => (
                    <option key={g.value} value={g.value}>
                      {g.name}
                      {!g.models.length && " · 模型待核验"}
                      {accounts.length > 1 ? ` · ${g.account}` : ""} ·{" "}
                      {g.rateMultiplier}×
                    </option>
                  ))}
                </select>
              </label>
              {app !== "workbuddy" && (
                <label>
                  模型
                  <select
                    aria-label="模型"
                    value={model}
                    disabled={!!busy || !prepared}
                    onChange={(e) => setModel(e.target.value)}
                  >
                    <option value="">选择模型</option>
                    {visibleModels.map((m) => (
                      <option key={m} value={m}>
                        {m}
                      </option>
                    ))}
                  </select>
                </label>
              )}
            </div>
            {app === "workbuddy" && prepared && (
              <div className="solo-model-list">
                <p>
                  将导入此分组全部 {prepared.models.length} 个文本模型，进入
                  WorkBuddy 后自行选择。
                </p>
                <details>
                  <summary>查看完整模型列表</summary>
                  <ul>
                    {prepared.models.map((m) => (
                      <li key={m}>{m}</li>
                    ))}
                  </ul>
                </details>
              </div>
            )}
            {app !== "workbuddy" && prepared && (
              <div className="solo-model-list" role="status">
                <p>
                  已获取 {prepared.models.length}{" "}
                  个可用模型，配置时会同步到客户端模型列表。
                </p>
                <Button
                  variant="outline"
                  disabled={!!busy || !selected}
                  onClick={() => selectGroup(selected)}
                >
                  <RefreshCw size={14} /> 重新同步模型列表
                </Button>
                {app === "claude" && (
                  <p className="solo-hint">
                    完整模型菜单需要 Claude Code 2.1.242
                    或更新版本；旧版请先通过官方安装入口更新。已存在的会话需要重新打开。
                  </p>
                )}
              </div>
            )}
            {!prepared && (
              <p className="solo-hint">
                选定分组后读取准确模型目录；已有 Key 会复用，刷新不会删除 Key。
              </p>
            )}
            <Button
              disabled={
                !!busy ||
                stale ||
                !ready?.canConfigure ||
                !token ||
                !prepared ||
                !model
              }
              onClick={apply}
            >
              配置并打开 <ArrowRight size={15} />
            </Button>
          </section>
          <section className="solo-recovery">
            <Button
              variant="ghost"
              disabled={!!busy || !token}
              onClick={() => setRestoreArmed(!restoreArmed)}
            >
              恢复首次接入前的配置
            </Button>
            {restoreArmed && (
              <>
                <p>
                  仅恢复这个软件在当前目录的原配置，不删除远端
                  Key。请先保存工作并完全退出软件。
                </p>
                <Button
                  variant="outline"
                  disabled={!!busy || !token}
                  onClick={restore}
                >
                  确认恢复原配置
                </Button>
              </>
            )}
          </section>
        </div>
        <aside className="solo-panel solo-help">
          <h2>只需选好软件和分组</h2>
          <p>
            首次启动软件后，Connect
            会自动识别实际目录。保存工作并退出软件后，再写入配置。
          </p>
          <p>
            配置完成返回首页。下次直接打开使用，无需重新申请 Key 或再次配置。
          </p>
          <p>同一分组的 Key 可以复用，软件之间的配置和备份分别保存。</p>
        </aside>
      </div>
      {busy && (
        <p className="solo-notice" role="status">
          <Loader2 className="animate-spin inline mr-2" size={16} />
          {busy}
        </p>
      )}
      {error && (
        <p className="solo-error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}
