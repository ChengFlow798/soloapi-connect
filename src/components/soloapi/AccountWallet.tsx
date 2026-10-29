import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Button } from "@/components/ui/button";
import { relayApi } from "@/lib/api/relay";

interface Wallet {
  id: number;
  label: string;
  balanceUsd: number | null;
  frozenUsd: number | null;
  activeSubscriptions: number | null;
  state: string;
  error: string | null;
  checkedAt: number;
}
const labels: Record<string, string> = {
  funded: "余额可用",
  subscription: "有有效套餐",
  empty: "待充值或开通套餐",
  unknown: "状态待确认",
  disabled: "账户暂不可用",
};

export function AccountWallet({ showLogin = true }: { showLogin?: boolean }) {
  const [rows, setRows] = useState<Wallet[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const last = useRef(0);
  const pending = useRef(false);
  const queued = useRef(false);
  const alive = useRef(true);
  const refresh = useCallback(async (force = true) => {
    if (pending.current) {
      if (force) queued.current = true;
      return;
    }
    if (!force && Date.now() - last.current < 30000) return;
    pending.current = true;
    setBusy(true);
    try {
      const next = await invoke<Wallet[]>("soloapi_account_status");
      if (alive.current) {
        setRows(next);
        setError("");
        last.current = Date.now();
      }
    } catch {
      if (alive.current)
        setError(
          "账户状态暂时无法读取。已有软件配置会保留，可以刷新或重新登录。",
        );
    } finally {
      pending.current = false;
      if (alive.current) setBusy(false);
      if (queued.current && alive.current) {
        queued.current = false;
        void refresh(true);
      }
    }
  }, []);
  useEffect(() => {
    alive.current = true;
    void refresh();
    const wake = () => {
      void refresh(false);
    };
    const updated = () => {
      void refresh(true);
    };
    window.addEventListener("focus", wake);
    window.addEventListener("soloapi-account-updated", updated);
    let disposed = false;
    const removers: (() => void)[] = [];
    const register = async () => {
      const consume = async () => {
        const intent = await invoke<string | null>("soloapi_take_open_intent");
        if (intent && !disposed) await refresh(true);
      };
      for (const event of ["soloapi-open-requested", "relay-purchase-closed"]) {
        try {
          const off = await listen(event, () => {
            void (event === "soloapi-open-requested"
              ? consume()
              : refresh(true));
          });
          if (disposed) off();
          else removers.push(off);
        } catch {
          /* Browser-only preview has no native event bus. */
        }
      }
      if (!disposed) await consume();
    };
    void register().catch(() => {});
    return () => {
      alive.current = false;
      disposed = true;
      removers.forEach((off) => off());
      window.removeEventListener("focus", wake);
      window.removeEventListener("soloapi-account-updated", updated);
    };
  }, [refresh]);
  const login = async () => {
    setBusy(true);
    setError("");
    try {
      await relayApi.importSite("https://susuantoken.com");
      window.dispatchEvent(new Event("soloapi-account-updated"));
      await refresh();
    } catch {
      setError("登录未完成，请重试。");
    } finally {
      setBusy(false);
    }
  };
  const logout = async () => {
    setBusy(true);
    setError("");
    try {
      await invoke("soloapi_logout");
      setRows([]);
      window.dispatchEvent(new Event("soloapi-account-updated"));
    } catch {
      setError("退出未完成，请重试。");
    } finally {
      setBusy(false);
    }
  };
  return (
    <section className="solo-panel solo-wallet" aria-label="账户余额与套餐">
      <div className="solo-home-toolbar">
        <h2>速算通账户</h2>
        <Button
          variant="outline"
          disabled={busy}
          onClick={() => void refresh()}
        >
          {busy ? "正在读取…" : "刷新余额"}
        </Button>
      </div>
      {!rows.length && !busy && (
        <p className="solo-hint">
          使用官网注册、充值的同一账号。登录后在这里查看余额和套餐。
        </p>
      )}
      {rows.map((row) => (
        <div className="solo-wallet-row" key={row.id}>
          <div>
            <strong>{row.label}</strong>
            <p className="solo-hint">
              {labels[row.state] ?? labels.unknown}
              {row.activeSubscriptions !== null && row.activeSubscriptions > 0
                ? ` · ${row.activeSubscriptions} 个有效套餐`
                : ""}
            </p>
          </div>
          <div className="solo-wallet-amount">
            <small>账户余额（USD）</small>
            <strong>
              {row.balanceUsd === null ? "—" : `$${row.balanceUsd.toFixed(2)}`}
            </strong>
            {row.frozenUsd !== null && row.frozenUsd > 0 && (
              <small>冻结 ${row.frozenUsd.toFixed(2)}</small>
            )}
          </div>
          <Button
            variant="outline"
            onClick={() =>
              void relayApi
                .purchase(row.id)
                .catch(() =>
                  setError("充值页面暂时无法打开，请重新登录后重试。"),
                )
            }
          >
            充值 / 套餐
          </Button>
          {row.error && (
            <p className="solo-hint solo-wallet-warning">
              {row.error.replace(/sk-[\w-]+/g, "[密钥已隐藏]")}
            </p>
          )}
        </div>
      ))}
      {showLogin && (
        <Button variant="ghost" disabled={busy} onClick={() => void login()}>
          {rows.length ? "更换账号 / 重新登录" : "注册或登录速算通"}
        </Button>
      )}
      {showLogin && rows.length > 0 && (
        <Button variant="ghost" disabled={busy} onClick={() => void logout()}>
          退出登录
        </Button>
      )}
      {rows.length > 0 && (
        <p className="solo-hint">
          助手只登录一个账号，更换成功后替换当前登录。退出仅清除助手登录状态，已接入的软件继续保留原配置。
        </p>
      )}
      {error && (
        <p className="solo-hint" role="status">
          {error}
        </p>
      )}
    </section>
  );
}
