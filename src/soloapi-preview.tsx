// Visual fixtures only. This entry point never contacts SoloAPI or native apps.
import ReactDOM from "react-dom/client";
import { mockIPC } from "@tauri-apps/api/mocks";
import { SoloWelcome, targets } from "./components/soloapi/SoloWelcome";
import "./index.css";
const models = [
  "gpt-6.1-sol",
  "gpt-6-astra",
  "claude-sonnet-4-6",
  "claude-opus-4-8",
  "deepseek-v4-pro",
  "glm-5",
];
let records = new URLSearchParams(location.search).has("empty")
  ? []
  : [
      {
        id: "codex-demo",
        app: "codex",
        account: "演示账号",
        group: "⭐GPT-企业级pro⭐【推荐】",
        model: "gpt-6.1-sol",
        modelCount: 1,
        status: "enabled",
        message: "配置已启用，直接打开软件并新建对话即可；无需再次配置。",
        running: false,
      },
      {
        id: "workbuddy-demo",
        app: "workbuddy",
        account: "演示账号",
        group: "综合模型分组（演示）",
        model: "gpt-6.1-sol",
        modelCount: 6,
        status: "modelsAdded",
        message:
          "模型已添加，打开 WorkBuddy 后选择所需模型即可；无需再次配置。",
        running: true,
      },
    ];
mockIPC((command, args) => {
  const input = args as { app?: string; model?: string; groupId?: number };
  switch (command) {
    case "soloapi_account_status":
      return [
        {
          id: 1,
          label: "演示账号",
          balanceUsd: 20,
          frozenUsd: 0,
          activeSubscriptions: 0,
          state: "funded",
          error: null,
          checkedAt: Date.now() / 1000,
        },
      ];
    case "soloapi_take_open_intent":
      return null;
    case "soloapi_connections":
      return records;
    case "soloapi_catalog":
      return [
        {
          id: 1,
          label: "演示账号",
          error: null,
          groups: [
            {
              id: 21,
              name: "⭐GPT-企业级pro⭐【推荐】",
              platform: "openai",
              rateMultiplier: 1,
              models,
              targets: targets.map((t) => t.id),
            },
          ],
        },
      ];
    case "soloapi_prepare_group":
      return {
        providerId: "demo-provider",
        sourceApp: input.app?.startsWith("claude") ? input.app : "codex",
        models:
          input.app === "claude-desktop"
            ? models.filter((m) => m.startsWith("claude-"))
            : models,
        model: "gpt-6.1-sol",
        keyCreated: false,
      };
    case "soloapi_preflight":
      return {
        installed: true,
        running: false,
        canConfigure: true,
        message: "软件已安装且已退出（模拟状态）",
        downloadUrl: "https://soloapi.cc/docs/",
      };
    case "soloapi_config_locations":
      return {
        automaticScan: true,
        choices: [
          {
            directories: ["C:\\Users\\Demo\\.client"],
            files: [
              { path: "C:\\Users\\Demo\\.client\\settings.json", exists: true },
            ],
            source: "运行位置（演示）",
            automatic: true,
            needsClientCheck: false,
          },
        ],
        recommended: 0,
        notice: "演示：已识别实际配置目录。",
      };
    case "soloapi_confirm_config_location":
      return "demo-confirmed";
    case "soloapi_connect_client":
      records = [
        ...records.filter((r) => r.app !== input.app),
        {
          id: `${input.app}-demo`,
          app: input.app!,
          account: "演示账号",
          group: "⭐GPT-企业级pro⭐【推荐】",
          model: input.model!,
          modelCount: input.app === "workbuddy" ? models.length : 1,
          status: input.app === "workbuddy" ? "modelsAdded" : "enabled",
          message: "配置完成（模拟状态）",
          running: false,
        },
      ];
      return { status: "switched", connectionId: `${input.app}-demo` };
    case "soloapi_open_connection":
      return;
    case "soloapi_restore":
      records = records.filter((r) => r.app !== input.app);
      return "原配置已恢复（模拟状态）";
    case "relay_import_site":
      return { relayId: 1 };
    case "open_external":
      return;
    default:
      return null;
  }
});
ReactDOM.createRoot(document.getElementById("root")!).render(
  <div className="solo-app">
    <div
      style={{
        padding: "8px 24px",
        background: "#ecdfb9",
        fontSize: 12,
        textAlign: "center",
      }}
    >
      界面演示 · 模拟账号和状态 · 未连接真实软件
    </div>
    <SoloWelcome />
  </div>,
);
