// Visual/interaction fixture only; not an installer entry point or a live API client.
import ReactDOM from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { mockIPC } from "@tauri-apps/api/mocks";
import { SoloWelcome } from "./components/soloapi/SoloWelcome";
import "./index.css";
let connected = false;
let closed = false;
mockIPC((command, args) => {
  const app = (args as { app?: string })?.app ?? "codex";
  const model = app === "codex" ? "gpt-6-astra" : "claude-sonnet-4-6";
  switch (command) {
    case "soloapi_config_locations": {
      const directory = `C:\\Users\\Demo\\${app === "workbuddy" ? ".workbuddy" : app === "dsh" ? ".dsh" : app === "codex" ? ".codex" : ".claude"}`;
      const dirs =
        app === "claude-desktop"
          ? [
              "C:\\Users\\Demo\\AppData\\Local\\Claude",
              "C:\\Users\\Demo\\AppData\\Local\\Claude-3p",
            ]
          : [directory];
      const files =
        app === "claude-desktop"
          ? [
              dirs[0] + "\\claude_desktop_config.json",
              dirs[1] + "\\claude_desktop_config.json",
              dirs[1] + "\\configLibrary\\soloapi-demo.json",
              dirs[1] + "\\configLibrary\\_meta.json",
            ]
          : [
              dirs[0] +
                "\\" +
                (app === "codex"
                  ? "config.toml"
                  : app === "workbuddy"
                    ? "models.json"
                    : app === "dsh"
                      ? "profiles\\desktop\\cordis.patch.yml"
                      : "settings.json"),
            ];
      return {
        automaticScan: true,
        choices: [
          {
            directories: dirs,
            source: "实际运行位置（演示）",
            automatic: true,
            needsClientCheck: false,
            files: files.map((path) => ({ path, exists: true })),
          },
        ],
        recommended: 0,
        notice: "流程演示：已自动识别配置位置，模拟退出后自动继续。",
      };
    }
    case "soloapi_confirm_config_location":
      return "preview-confirmed";
    case "soloapi_connect_client":
      return {
        status: "switched",
        writtenFiles:
          app === "dsh"
            ? [
                "C:\\Users\\Demo\\.dsh\\profiles\\desktop\\cordis.patch.yml",
                "C:\\Users\\Demo\\.dsh\\.credentials.yaml",
              ]
            : [
                app === "workbuddy"
                  ? "C:\\Users\\Demo\\.workbuddy\\models.json"
                  : app === "codex"
                    ? "C:\\Users\\Demo\\.codex\\config.toml"
                    : app === "claude"
                      ? "C:\\Users\\Demo\\.claude\\settings.json"
                      : "C:\\Users\\Demo\\AppData\\Local\\Claude-3p\\configLibrary\\soloapi-demo.json",
              ],
      };
    case "soloapi_preflight": {
      const running = !closed;
      closed = true;
      return {
        installed: true,
        running,
        canConfigure: !running,
        message: running
          ? "目标软件仍在运行，请保存工作并完全退出，包括后台进程。"
          : "软件已安装且已退出，可以继续确认配置位置。",
        downloadUrl: "https://soloapi.cc/docs/",
      };
    }
    case "relay_import_site":
      connected = true;
      return { relayId: 1 };
    case "relay_refresh":
      return {};
    case "soloapi_desktop_groups":
      return connected
        ? [
            {
              id: 1,
              siteOrigin: "https://api.soloapi.cc",
              siteName: "SoloAPI",
              accountLabel: "演示账户 · 非真实数据",
              tiers: [
                {
                  providerId: "gpt-demo",
                  appId: "codex",
                  groupName: "GPT 企业级",
                  displayName: "GPT 企业级",
                  model: "gpt-6-astra",
                  models: ["gpt-6-astra"],
                  rateMultiplier: 0.35,
                },
                {
                  providerId: "claude-demo",
                  appId: "claude",
                  groupName: "Claude 满血",
                  displayName: "Claude 满血",
                  model: "claude-sonnet-4-6",
                  models: ["claude-sonnet-4-6"],
                  rateMultiplier: 0.5,
                },
                {
                  providerId: "cn-demo",
                  appId: "codex",
                  groupName: "国模特惠",
                  displayName: "国模特惠",
                  model: "kimi-k3",
                  models: ["kimi-k3", "deepseek-v4-pro", "glm-5.3"],
                  rateMultiplier: 0.15,
                },
                {
                  providerId: "gemini-demo",
                  appId: "gemini",
                  groupName: "Gemini 渠道",
                  displayName: "Gemini 渠道",
                  model: "gemini-3.1-pro-preview",
                  models: ["gemini-3.1-pro-preview"],
                  rateMultiplier: 0.4,
                },
              ],
            },
          ]
        : [];
    case "relay_list_relays":
      return connected
        ? [
            {
              id: 1,
              siteOrigin: "https://api.soloapi.cc",
              siteName: "SoloAPI",
              accountLabel: "演示账户 · 非真实数据",
              tiers: [
                {
                  providerId: "demo",
                  appId: app,
                  displayName: "SoloAPI 标准分组",
                  model,
                  models: [model],
                  rateMultiplier: 1,
                },
              ],
            },
          ]
        : [];
    case "relay_switch_tier":
    case "relay_switch_tier_model":
      return { status: "switched" };
    case "soloapi_verify":
      return {
        success: true,
        model,
        message:
          "流程演示：真实版本会在此调用 SoloAPI，当前预览没有发出模型请求。",
      };
    case "soloapi_restore":
      return "流程演示：原配置已恢复（未修改真实文件）。";
    case "soloapi_open_client":
    case "soloapi_open_codex_for_detection":
    case "soloapi_open_client_for_detection":
    case "soloapi_prepare_direct":
      return;
    case "open_external":
      return;
    default:
      throw new Error(`Preview does not implement ${command}`);
  }
});
ReactDOM.createRoot(document.getElementById("root")!).render(
  <QueryClientProvider client={new QueryClient()}>
    <div
      style={{
        background: "#e8eee4",
        textAlign: "center",
        padding: 6,
        fontSize: 11,
        color: "#5d7457",
      }}
    >
      界面与流程预览 · 使用模拟账户 · 不修改本机配置
    </div>
    <SoloWelcome />
  </QueryClientProvider>,
);
