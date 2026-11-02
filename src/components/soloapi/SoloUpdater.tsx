import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ArrowDownToLine, Loader2, Sparkles } from "lucide-react";
import ReactMarkdown from "react-markdown";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import type { AppUpdateCheckResult, UpdateInfo } from "@/lib/updater";
import { version } from "../../../package.json";

interface Progress {
  version: string;
  downloaded: number;
  total: number | null;
  phase: string;
}

export function SoloUpdater() {
  const [info, setInfo] = useState<UpdateInfo | null>(null);
  const [open, setOpen] = useState(false);
  const [checking, setChecking] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [error, setError] = useState("");
  const [message, setMessage] = useState("");
  const checkPending = useRef(false);
  const installPending = useRef(false);
  const startup = useRef<Promise<AppUpdateCheckResult> | null>(null);

  const accept = useCallback(
    (result: AppUpdateCheckResult, manual: boolean) => {
      setError("");
      if (result.status === "available") {
        setInfo(result.info);
        setOpen(true);
        setMessage("");
      } else {
        setInfo(null);
        setMessage(manual ? "当前已是最新版本" : "");
      }
    },
    [],
  );

  useEffect(() => {
    let active = true;
    // One request under StrictMode. Dismissal is deliberately never persisted.
    startup.current ??= invoke<AppUpdateCheckResult>("soloapi_check_update");
    checkPending.current = true;
    setChecking(true);
    void startup.current
      .then((result) => {
        if (active) accept(result, false);
      })
      .catch(() => {
        if (active) setMessage("暂时无法检查更新，可点击重试");
      })
      .finally(() => {
        if (active) {
          setChecking(false);
          checkPending.current = false;
        }
      });
    return () => {
      active = false;
    };
  }, [accept]);

  const check = async (force = false) => {
    if (checkPending.current || installPending.current) return;
    if (info && !force) {
      setOpen(true);
      return;
    }
    checkPending.current = true;
    setChecking(true);
    setMessage("");
    try {
      accept(await invoke<AppUpdateCheckResult>("soloapi_check_update"), true);
    } catch {
      setMessage("暂时无法检查更新，请检查网络后重试");
    } finally {
      setChecking(false);
      checkPending.current = false;
    }
  };

  const install = async () => {
    if (!info || installPending.current) return;
    installPending.current = true;
    setInstalling(true);
    setProgress(null);
    setError("");
    let off: (() => void) | undefined;
    try {
      off = await listen<Progress>("soloapi-update-progress", (event) => {
        if (event.payload.version === info.availableVersion)
          setProgress(event.payload);
      });
      await invoke("soloapi_install_update", {
        expectedVersion: info.availableVersion,
      });
      setMessage("安装程序已启动，更新后将重新打开助手");
    } catch (cause) {
      setError(String(cause instanceof Error ? cause.message : cause));
    } finally {
      off?.();
      installPending.current = false;
      setInstalling(false);
    }
  };
  const percent =
    progress?.total && progress.total > 0
      ? Math.min(100, Math.round((progress.downloaded / progress.total) * 100))
      : null;

  return (
    <>
      <div className="solo-update-control">
        <Button
          variant="outline"
          className={info ? "solo-update-available" : ""}
          disabled={checking || installing}
          onClick={() => void check()}
        >
          {checking ? (
            <Loader2 size={15} className="animate-spin" />
          ) : (
            <ArrowDownToLine size={15} />
          )}
          {info
            ? `发现新版本 v${info.availableVersion}`
            : `v${version} · ${checking ? "正在检查" : "检查更新"}`}
        </Button>
        {message && (
          <span className="solo-update-status" role="status">
            {message}
          </span>
        )}
      </div>
      <Dialog
        open={open && !!info}
        onOpenChange={(value) => {
          if (!installPending.current) setOpen(value);
        }}
      >
        <DialogContent
          className="solo-update-dialog w-[calc(100vw-40px)] max-w-[760px] gap-0 p-0 sm:rounded-[20px]"
          showCloseButton={!installing}
          closeButtonLabel="关闭更新提醒"
        >
          <div className="solo-update-title">
            <span className="solo-update-icon">
              <Sparkles size={23} />
            </span>
            <DialogTitle>发现新版本</DialogTitle>
          </div>
          <div className="solo-update-body">
            <strong className="solo-update-version">
              v{info?.availableVersion}
            </strong>
            <DialogDescription>
              当前版本 v{info?.currentVersion ?? version}，新版本已可用。
            </DialogDescription>
            <div className="solo-update-notes">
              <h3>更新内容</h3>
              <ReactMarkdown>
                {info?.notes || "改进接入体验与稳定性。"}
              </ReactMarkdown>
            </div>
            {installing && (
              <div role="status" className="solo-update-progress">
                <p>
                  {progress?.phase === "installing"
                    ? "校验通过，正在安装并重启助手…"
                    : `正在下载并校验更新${percent !== null ? ` ${percent}%` : "…"}`}
                </p>
                {percent !== null && (
                  <progress
                    max={100}
                    value={percent}
                    aria-label="更新下载进度"
                  />
                )}
              </div>
            )}
            {error && (
              <div>
                <p className="solo-update-error" role="alert">
                  {error}
                </p>
                <Button
                  variant="ghost"
                  disabled={checking || installing}
                  onClick={() => void check(true)}
                >
                  重新检查更新
                </Button>
              </div>
            )}
          </div>
          <div className="solo-update-footer">
            <small>更新将重启助手；账号、接入记录和备份会保留。</small>
            <Button
              variant="outline"
              disabled={installing}
              onClick={() => setOpen(false)}
            >
              暂不更新
            </Button>
            <Button disabled={installing} onClick={() => void install()}>
              {installing ? (
                <Loader2 size={16} className="animate-spin" />
              ) : (
                <ArrowDownToLine size={16} />
              )}
              {installing ? "正在更新" : "立即更新"}
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </>
  );
}
