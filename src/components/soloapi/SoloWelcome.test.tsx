import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { SoloWelcome } from "./SoloWelcome";
const mocks = vi.hoisted(() => ({
  invoke: vi.fn(),
  list: vi.fn(),
  importSite: vi.fn(),
  refresh: vi.fn(),
  switchModel: vi.fn(),
  switchTier: vi.fn(),
  locations: vi.fn(),
  confirm: vi.fn(),
  apply: vi.fn(),
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (command: string, args: Record<string, unknown>) => {
    if (command === "soloapi_config_locations") return mocks.locations(args);
    if (command === "soloapi_confirm_config_location")
      return mocks.confirm(args);
    if (command === "soloapi_connect_client") return mocks.apply(args);
    return mocks.invoke(command, args);
  },
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@/lib/api/relay", () => ({
  relayApi: {
    listRelays: mocks.list,
    importSite: mocks.importSite,
    refresh: mocks.refresh,
    switchTierModel: mocks.switchModel,
    switchTier: mocks.switchTier,
  },
}));
const ready = {
  installed: true,
  running: false,
  canConfigure: true,
  message: "已安装且已退出",
  downloadUrl: "https://example.test",
};
const account = {
  id: 1,
  siteOrigin: "https://api.soloapi.cc",
  siteName: "SoloAPI",
  accountLabel: "示例账户",
  tiers: [
    {
      providerId: "tier-1",
      appId: "codex",
      displayName: "标准组",
      model: "gpt-test",
      models: ["gpt-test"],
      rateMultiplier: 1,
    },
  ],
};
function mount() {
  return render(
    <QueryClientProvider
      client={
        new QueryClient({ defaultOptions: { queries: { retry: false } } })
      }
    >
      <SoloWelcome />
    </QueryClientProvider>,
  );
}
async function select() {
  await screen.findByRole("option", { name: "标准组 · 1×" });
  fireEvent.change(screen.getByLabelText("可用分组"), {
    target: { value: "tier-1" },
  });
  const confirm = await screen.findByRole("button", { name: "确认使用此位置" });
  if (!(confirm as HTMLButtonElement).disabled) {
    fireEvent.click(confirm);
    await screen.findByRole("button", { name: "位置已确认 · 可重新核对" });
  }
}
beforeEach(() => {
  vi.resetAllMocks();
  mocks.invoke.mockResolvedValue(ready);
  mocks.list.mockResolvedValue([account]);
  mocks.switchModel.mockResolvedValue({ status: "switched" });
  mocks.locations.mockResolvedValue({
    automaticScan: false,
    choices: [
      {
        directories: ["C:\\Users\\Example\\.codex"],
        source: "系统用户目录",
        needsClientCheck: false,
        files: [
          { path: "C:\\Users\\Example\\.codex\\config.toml", exists: true },
        ],
      },
    ],
    recommended: 0,
    notice: "核对完整路径",
  });
  mocks.confirm.mockResolvedValue("confirmed-path");
  mocks.apply.mockImplementation(async ({ app, providerId, model }) => ({
    ...(await (app === "codex"
      ? mocks.switchModel(providerId, app, model, false)
      : mocks.switchTier(providerId, app, false))),
    writtenFiles: ["C:\\Users\\Example\\.codex\\config.toml"],
  }));
});
describe("SoloAPI first-run safety", () => {
  it.each([
    ["workbuddy", "WorkBuddy"],
    ["dsh", "DeepSeek Harness"],
  ] as const)(
    "configures %s by runtime location and category without URL or key entry",
    async (target, label) => {
      const groups = [
        {
          ...account.tiers[0],
          providerId: "gpt-group",
          appId: "codex",
          groupName: "GPT 企业",
          displayName: "GPT 企业",
          model: "gpt-test",
          models: ["gpt-test"],
        },
        {
          ...account.tiers[0],
          providerId: "cn-group",
          appId: "codex",
          groupName: "国模特惠",
          displayName: "国模特惠",
          model: "kimi-k3",
          models: ["kimi-k3", "deepseek-test"],
        },
        {
          ...account.tiers[0],
          providerId: "claude-group",
          appId: "claude",
          groupName: "Claude 满血",
          displayName: "Claude 满血",
          model: "claude-test",
          models: ["claude-test"],
        },
      ];
      mocks.invoke.mockImplementation(async (command) =>
        command === "soloapi_desktop_groups"
          ? [{ ...account, tiers: groups }]
          : ready,
      );
      mocks.locations.mockResolvedValue({
        automaticScan: true,
        choices: [
          {
            directories: ["E:\\actual-home"],
            source: "运行时",
            automatic: true,
            needsClientCheck: false,
            files: [{ path: "E:\\actual-home\\models.json", exists: true }],
          },
        ],
        recommended: 0,
        notice: "已自动识别",
      });
      mocks.apply.mockResolvedValue({
        status: "switched",
        writtenFiles: ["E:\\actual-home\\models.json"],
      });
      mount();
      fireEvent.click(screen.getByRole("button", { name: new RegExp(label) }));
      await screen.findByText("自动定位已完成，可以继续接入。");
      fireEvent.click(await screen.findByRole("button", { name: /国产模型/ }));
      expect(
        screen.queryByRole("option", { name: /GPT 企业/ }),
      ).not.toBeInTheDocument();
      fireEvent.change(screen.getByLabelText("可用分组"), {
        target: { value: "cn-group" },
      });
      fireEvent.change(screen.getByLabelText("模型"), {
        target: { value: "deepseek-test" },
      });
      fireEvent.click(
        screen.getByRole("button", { name: "安全检查并一键接入" }),
      );
      await screen.findByRole("button", { name: "配置已保存 · 可重新应用" });
      expect(mocks.apply).toHaveBeenCalledWith(
        expect.objectContaining({
          app: target,
          sourceApp: "codex",
          providerId: "cn-group",
          model: "deepseek-test",
          locationToken: "confirmed-path",
        }),
      );
      expect(
        screen.queryByRole("button", { name: "高级：查看其他位置" }),
      ).not.toBeInTheDocument();
      expect(
        screen.queryByLabelText(/API Key|Base URL/),
      ).not.toBeInTheDocument();
      fireEvent.click(
        screen.getByRole("button", { name: /Claude.*个可选分组/ }),
      );
      expect(screen.getByLabelText("可用分组")).toHaveValue("");
      expect(
        screen.getByRole("button", { name: "安全检查并一键接入" }),
      ).toBeDisabled();
    },
  );
  it.each([
    [
      "claude-desktop",
      /Claude Desktop 桌面版/,
      ["C:\\local\\Claude", "C:\\local\\Claude-3p"],
    ],
    ["claude", /Claude Code 命令行版/, ["D:\\custom-code"]],
  ] as const)(
    "automatically locates and imports the shared Claude group for %s without a path chooser",
    async (target, label, dirs) => {
      mocks.locations.mockImplementation(async ({ app }) => ({
        automaticScan: true,
        choices: [
          {
            directories: app === target ? dirs : ["C:\\Users\\Example\\.codex"],
            source: "实际运行位置",
            automatic: true,
            needsClientCheck: false,
            files:
              app === "claude-desktop"
                ? [
                    {
                      path: dirs[0] + "\\claude_desktop_config.json",
                      exists: true,
                    },
                    {
                      path: dirs[1] + "\\claude_desktop_config.json",
                      exists: false,
                    },
                    {
                      path: dirs[1] + "\\configLibrary\\soloapi.json",
                      exists: false,
                    },
                  ]
                : [{ path: dirs[0] + "\\settings.json", exists: false }],
          },
        ],
        recommended: 0,
        notice: "已自动识别，无需选择文件",
      }));
      mocks.list.mockImplementation(async (app) => [
        {
          ...account,
          tiers: [
            {
              ...account.tiers[0],
              appId: app,
              providerId: "claude-shared",
              model: "claude-sonnet-4-6",
            },
          ],
        },
      ]);
      mocks.apply.mockResolvedValue({
        status: "switched",
        writtenFiles: [dirs[0] + "\\settings.json"],
      });
      mount();
      fireEvent.click(screen.getByRole("button", { name: label }));
      await screen.findByText("自动定位已完成，可以继续接入。");
      expect(mocks.confirm).toHaveBeenCalledWith({
        app: target,
        directories: dirs,
        clientVerified: false,
      });
      expect(screen.queryByLabelText("配置位置")).not.toBeInTheDocument();
      expect(
        screen.queryByRole("button", {
          name: /手动定位配置文件|选择桌面目录|选择网关目录/,
        }),
      ).not.toBeInTheDocument();
      fireEvent.change(screen.getByLabelText("可用分组"), {
        target: { value: "claude-shared" },
      });
      fireEvent.click(
        screen.getByRole("button", { name: "安全检查并一键接入" }),
      );
      await screen.findByRole("button", { name: "配置已保存 · 可重新应用" });
      expect(mocks.apply).toHaveBeenCalledWith(
        expect.objectContaining({
          app: target,
          providerId: "claude-shared",
          locationToken: "confirmed-path",
        }),
      );
    },
  );
  it.each([
    ["claude-desktop", /Claude Desktop 桌面版/, "Claude 桌面版"],
    ["claude", /Claude Code 命令行版/, "Claude Code"],
  ] as const)(
    "opens %s for automatic discovery without presenting folders",
    async (target, label, name) => {
      mocks.locations.mockResolvedValue({
        automaticScan: true,
        choices: [],
        recommended: null,
        notice: "请打开一次客户端，软件会自动识别",
      });
      mount();
      fireEvent.click(screen.getByRole("button", { name: label }));
      await screen.findByText("请打开一次客户端，软件会自动识别");
      expect(mocks.confirm).not.toHaveBeenCalled();
      fireEvent.click(
        screen.getByRole("button", { name: `打开 ${name} 并自动识别` }),
      );
      await waitFor(() =>
        expect(mocks.invoke).toHaveBeenCalledWith(
          "soloapi_open_client_for_detection",
          { app: target },
        ),
      );
      expect(screen.queryByLabelText("配置位置")).not.toBeInTheDocument();
    },
  );
  it("automatically accepts a proven runtime location after exit without asking a novice to choose files", async () => {
    mocks.locations.mockResolvedValue({
      automaticScan: true,
      choices: [
        {
          directories: ["C:\\actual-codex"],
          source: "Codex 实际运行位置",
          automatic: true,
          needsClientCheck: false,
          files: [{ path: "C:\\actual-codex\\config.toml", exists: true }],
        },
      ],
      recommended: 0,
      notice: "已从实际运行环境自动识别",
    });
    mount();
    await screen.findByText("自动定位已完成，可以继续接入。");
    expect(mocks.confirm).toHaveBeenCalledWith({
      app: "codex",
      directories: ["C:\\actual-codex"],
      clientVerified: false,
    });
    expect(
      screen.queryByRole("button", { name: "手动定位配置文件" }),
    ).not.toBeInTheDocument();
    expect(screen.queryByLabelText("配置位置")).not.toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("可用分组"), {
      target: { value: "tier-1" },
    });
    expect(
      screen.getByRole("button", { name: "安全检查并一键接入" }),
    ).toBeEnabled();
  });
  it("captures runtime location while open and confirms only after exit", async () => {
    mocks.locations.mockResolvedValue({
      automaticScan: true,
      choices: [
        {
          directories: ["C:\\actual-codex"],
          source: "Codex 实际运行位置",
          automatic: true,
          needsClientCheck: false,
          files: [{ path: "C:\\actual-codex\\config.toml", exists: true }],
        },
      ],
      recommended: 0,
      notice: "已自动找到位置，请退出 Codex",
    });
    mocks.invoke.mockResolvedValue({
      ...ready,
      running: true,
      canConfigure: false,
      message: "仍在运行",
    });
    mount();
    await screen.findByText("已自动找到位置，请退出 Codex");
    expect(mocks.confirm).not.toHaveBeenCalled();
    mocks.invoke.mockResolvedValue(ready);
    fireEvent.click(screen.getByRole("button", { name: "重新检测" }));
    await screen.findByText("自动定位已完成，可以继续接入。");
    expect(mocks.confirm).toHaveBeenCalledTimes(1);
  });
  it("does not automatically confirm a merely guessed default and can open Codex for discovery", async () => {
    mocks.locations.mockResolvedValue({
      automaticScan: true,
      choices: [
        {
          directories: ["C:\\Users\\Example\\.codex"],
          source: "默认位置",
          automatic: false,
          needsClientCheck: false,
          files: [
            { path: "C:\\Users\\Example\\.codex\\config.toml", exists: false },
          ],
        },
      ],
      recommended: 0,
      notice: "请先打开一次 Codex，助手会自动识别",
    });
    mount();
    await screen.findByText("请先打开一次 Codex，助手会自动识别");
    expect(mocks.confirm).not.toHaveBeenCalled();
    fireEvent.click(
      screen.getByRole("button", { name: "打开 Codex 并自动识别" }),
    );
    await waitFor(() =>
      expect(mocks.invoke).toHaveBeenCalledWith(
        "soloapi_open_client_for_detection",
        { app: "codex" },
      ),
    );
  });
  it("keeps multiple actual runtime homes unresolved rather than choosing a recent file", async () => {
    mocks.locations.mockResolvedValue({
      automaticScan: true,
      choices: ["C:\\one", "D:\\two"].map((directory) => ({
        directories: [directory],
        files: [{ path: directory + "\\config.toml", exists: true }],
        source: "实际运行环境",
        automatic: false,
        needsClientCheck: true,
      })),
      recommended: null,
      notice: "检测到多个独立环境，请只保留目标 Codex 窗口",
    });
    mount();
    await screen.findByText("检测到多个独立环境，请只保留目标 Codex 窗口");
    expect(mocks.confirm).not.toHaveBeenCalled();
    expect(screen.queryByLabelText("配置位置")).not.toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "安全检查并一键接入" }),
    ).toBeDisabled();
  });
  it("keeps automatic retry and support instructions instead of asking novices to locate files on failure", async () => {
    mocks.locations.mockRejectedValue("自动定位失败");
    mount();
    expect(await screen.findByRole("alert")).toHaveTextContent("自动定位失败");
    expect(
      screen.queryByRole("button", { name: "手动定位配置文件" }),
    ).not.toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "打开 Codex 并自动识别" }),
    ).toBeEnabled();
    expect(
      screen.getByRole("button", { name: "安全检查并一键接入" }),
    ).toBeDisabled();
  });
  it("blocks import until the displayed full configuration path is confirmed", async () => {
    mount();
    await screen.findByRole("option", { name: "标准组 · 1×" });
    fireEvent.change(screen.getByLabelText("可用分组"), {
      target: { value: "tier-1" },
    });
    expect(
      await screen.findByText("C:\\Users\\Example\\.codex\\config.toml"),
    ).toBeVisible();
    expect(
      screen.getByRole("button", { name: "安全检查并一键接入" }),
    ).toBeDisabled();
    expect(mocks.apply).not.toHaveBeenCalled();
    fireEvent.click(
      await screen.findByRole("button", { name: "确认使用此位置" }),
    );
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "安全检查并一键接入" }),
      ).toBeEnabled(),
    );
  });
  it("does not guess between two locations and requires explicit client-location verification", async () => {
    mocks.locations.mockResolvedValue({
      automaticScan: false,
      choices: [
        {
          directories: ["C:\\Users\\Example\\.codex"],
          files: [
            { path: "C:\\Users\\Example\\.codex\\config.toml", exists: true },
          ],
          source: "用户目录",
          needsClientCheck: false,
        },
        {
          directories: ["C:\\.codex"],
          files: [{ path: "C:\\.codex\\config.toml", exists: true }],
          source: "发现的其他位置",
          needsClientCheck: true,
        },
      ],
      recommended: null,
      notice: "发现多个位置",
    });
    mount();
    await screen.findByText("发现多个位置");
    expect(screen.getByLabelText("配置位置")).toHaveValue("");
    fireEvent.change(screen.getByLabelText("配置位置"), {
      target: { value: "1" },
    });
    expect(
      screen.getByRole("button", { name: "确认使用此位置" }),
    ).toBeDisabled();
    fireEvent.click(
      screen.getByRole("checkbox", {
        name: "我已核对，这是客户端实际使用的全局配置位置",
      }),
    );
    fireEvent.click(screen.getByRole("button", { name: "确认使用此位置" }));
    await screen.findByRole("button", { name: "位置已确认 · 可重新核对" });
    expect(mocks.confirm).toHaveBeenCalledWith({
      app: "codex",
      directories: ["C:\\.codex"],
      clientVerified: true,
    });
  });
  it("invalidates path confirmation and reloads locations when the backend detects a changed target", async () => {
    mount();
    await select();
    mocks.apply.mockRejectedValue("配置位置已经变化，请重新确认");
    fireEvent.click(screen.getByRole("button", { name: "安全检查并一键接入" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "配置位置已经变化",
    );
    expect(
      screen.getByRole("button", { name: "安全检查并一键接入" }),
    ).toBeDisabled();
    expect(
      screen.queryByRole("button", { name: "打开目标软件" }),
    ).not.toBeInTheDocument();
    expect(mocks.locations.mock.calls.length).toBeGreaterThan(1);
  });
  it("only exposes the three connection targets and no advanced workspace", async () => {
    mount();
    await select();
    expect(
      screen.getByRole("button", { name: /Claude Desktop 桌面版/ }),
    ).toBeVisible();
    expect(
      screen.getByRole("button", { name: /Claude Code 命令行版/ }),
    ).toBeVisible();
    expect(screen.queryByText("打开高级工作台")).not.toBeInTheDocument();
    expect(screen.queryByText(/MCP|Skills|生图/)).not.toBeInTheDocument();
  });
  it.each([
    ["claude-desktop", /Claude Desktop 桌面版/],
    ["claude", /Claude Code 命令行版/],
  ] as const)(
    "imports the same Claude group into the selected %s client",
    async (target, label) => {
      mocks.list.mockImplementation(async (app) => [
        {
          ...account,
          tiers: [
            {
              ...account.tiers[0],
              appId: app,
              providerId: "claude-shared",
              model: "claude-sonnet-4-6[1m]",
            },
          ],
        },
      ]);
      mocks.switchTier.mockResolvedValue({ status: "switched" });
      mount();
      fireEvent.click(screen.getByRole("button", { name: label }));
      await screen.findByRole("option", { name: "标准组 · 1×" });
      fireEvent.change(screen.getByLabelText("可用分组"), {
        target: { value: "claude-shared" },
      });
      fireEvent.click(
        await screen.findByRole("button", { name: "确认使用此位置" }),
      );
      await waitFor(() =>
        expect(
          screen.getByRole("button", { name: "安全检查并一键接入" }),
        ).toBeEnabled(),
      );
      fireEvent.click(
        screen.getByRole("button", { name: "安全检查并一键接入" }),
      );
      await screen.findByRole("button", { name: "配置已保存 · 可重新应用" });
      expect(mocks.apply).toHaveBeenCalledWith(
        expect.objectContaining({
          app: target,
          locationToken: "confirmed-path",
        }),
      );
      expect(mocks.switchTier).toHaveBeenCalledWith(
        "claude-shared",
        target,
        false,
      );
      expect(mocks.switchModel).not.toHaveBeenCalled();
    },
  );
  it("offers the official installer and blocks an uninstalled client", async () => {
    mocks.invoke.mockResolvedValue({
      ...ready,
      installed: false,
      canConfigure: false,
      message: "尚未安装",
    });
    mount();
    await select();
    expect(
      screen.getByRole("link", { name: "前往官方安装页面" }),
    ).toHaveAttribute("href", ready.downloadUrl);
    expect(
      screen.getByRole("button", { name: "安全检查并一键接入" }),
    ).toBeDisabled();
  });
  it("requires a distinct restore action and clears the completed state", async () => {
    mount();
    await select();
    fireEvent.click(screen.getByRole("button", { name: "安全检查并一键接入" }));
    await screen.findByRole("button", { name: "配置已保存 · 可重新应用" });
    mocks.invoke.mockResolvedValue("已恢复原配置");
    fireEvent.click(screen.getByRole("button", { name: "恢复原配置" }));
    expect(mocks.invoke).not.toHaveBeenCalledWith(
      "soloapi_restore",
      expect.anything(),
    );
    fireEvent.click(
      screen.getByRole("button", { name: "确认恢复首次接入前配置" }),
    );
    await screen.findByText("已恢复原配置");
    expect(mocks.invoke).toHaveBeenCalledWith("soloapi_restore", {
      app: "codex",
      locationToken: "confirmed-path",
    });
    expect(screen.getByRole("button", { name: "发送测试消息" })).toBeDisabled();
  });
  it("blocks configuration while the client is running", async () => {
    mocks.invoke.mockResolvedValue({
      ...ready,
      running: true,
      canConfigure: false,
      message: "仍在运行",
    });
    mount();
    await select();
    expect(
      screen.getByRole("button", { name: "安全检查并一键接入" }),
    ).toBeDisabled();
    expect(mocks.switchModel).not.toHaveBeenCalled();
  });
  it("checks again before writing even if the last check passed", async () => {
    mount();
    await select();
    mocks.invoke.mockResolvedValue({
      ...ready,
      running: true,
      canConfigure: false,
      message: "请先完全退出",
    });
    fireEvent.click(screen.getByRole("button", { name: "安全检查并一键接入" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("请先完全退出");
    expect(mocks.switchModel).not.toHaveBeenCalled();
  });
  it("does not treat a saved configuration as a successful model call", async () => {
    mount();
    await select();
    fireEvent.click(screen.getByRole("button", { name: "安全检查并一键接入" }));
    await screen.findByRole("button", { name: "配置已保存 · 可重新应用" });
    expect(
      screen.queryByText("接入完成。以后打开软件就能继续使用。"),
    ).not.toBeInTheDocument();
    expect(screen.getByRole("checkbox")).not.toBeChecked();
    expect(screen.getByRole("button", { name: "打开目标软件" })).toBeEnabled();
    expect(mocks.invoke).not.toHaveBeenCalledWith(
      "soloapi_verify",
      expect.anything(),
    );
  });
  it("keeps the optional probe separate from the user's actual client reply confirmation", async () => {
    mount();
    await select();
    fireEvent.click(screen.getByRole("button", { name: "安全检查并一键接入" }));
    await screen.findByRole("button", { name: "配置已保存 · 可重新应用" });
    mocks.invoke.mockResolvedValue({
      success: true,
      model: "gpt-test",
      message: "真实调用通过",
    });
    fireEvent.click(screen.getByRole("button", { name: "发送测试消息" }));
    const checkbox = await screen.findByRole("checkbox");
    expect(
      screen.queryByText("接入完成。以后打开软件就能继续使用。"),
    ).not.toBeInTheDocument();
    fireEvent.click(checkbox);
    expect(
      screen.getByText("接入完成。以后打开软件就能继续使用。"),
    ).toBeVisible();
  });
  it("does not offer foreign relay tiers on the SoloAPI screen", async () => {
    mocks.list.mockResolvedValue([
      { ...account, siteOrigin: "https://other.example" },
    ]);
    mount();
    await waitFor(() => expect(mocks.list).toHaveBeenCalled());
    expect(
      screen.queryByRole("option", { name: "标准组 · 1×" }),
    ).not.toBeInTheDocument();
  });
  it("keeps installation detection visible if account loading fails", async () => {
    mocks.list.mockRejectedValue("账户数据读取失败");
    mount();
    expect(await screen.findByText(ready.message)).toBeVisible();
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "账户数据读取失败",
    );
    expect(
      screen.queryByText("正在检查软件安装与后台进程…"),
    ).not.toBeInTheDocument();
  });
  it("stops the detection placeholder on failure and can retry safely", async () => {
    mocks.invoke.mockRejectedValue("检测超时");
    mount();
    await select();
    expect(
      await screen.findByText("无法确认软件状态，请点击重新检测。"),
    ).toBeVisible();
    expect(
      screen.getByRole("button", { name: "安全检查并一键接入" }),
    ).toBeDisabled();
    mocks.invoke.mockResolvedValue(ready);
    fireEvent.click(screen.getByRole("button", { name: "重新检测" }));
    expect(await screen.findByText(ready.message)).toBeVisible();
    expect(
      screen.getByRole("button", { name: "安全检查并一键接入" }),
    ).toBeDisabled();
    fireEvent.click(
      await screen.findByRole("button", { name: "确认使用此位置" }),
    );
    await screen.findByRole("button", { name: "位置已确认 · 可重新核对" });
    expect(
      screen.getByRole("button", { name: "安全检查并一键接入" }),
    ).toBeEnabled();
    expect(mocks.switchModel).not.toHaveBeenCalled();
  });
  it.each([false, true])(
    "rechecks after opening the client (detection fails: %s)",
    async (fails) => {
      mount();
      await select();
      fireEvent.click(
        screen.getByRole("button", { name: "安全检查并一键接入" }),
      );
      await screen.findByRole("button", { name: "配置已保存 · 可重新应用" });
      mocks.invoke.mockResolvedValue({
        success: true,
        model: "gpt-test",
        message: "调用通过",
      });
      fireEvent.click(screen.getByRole("button", { name: "发送测试消息" }));
      await screen.findByRole("button", { name: "打开目标软件" });
      mocks.invoke.mockImplementation(async (command) => {
        if (command === "soloapi_open_client") return;
        if (fails) throw "重新检测失败";
        return {
          ...ready,
          running: true,
          canConfigure: false,
          message: "客户端已打开，请完全退出后才能修改配置",
        };
      });
      fireEvent.click(screen.getByRole("button", { name: "打开目标软件" }));
      expect(
        await screen.findByText(
          fails
            ? "无法确认软件状态，请点击重新检测。"
            : "客户端已打开，请完全退出后才能修改配置",
        ),
      ).toBeVisible();
      expect(
        screen.queryByText("正在检查软件安装与后台进程…"),
      ).not.toBeInTheDocument();
      expect(
        screen.getByRole("button", { name: "配置已保存 · 可重新应用" }),
      ).toBeDisabled();
      expect(
        screen.queryByText("接入完成。以后打开软件就能继续使用。"),
      ).not.toBeInTheDocument();
    },
  );
  it("keeps a failed launch separate from configuration and call success", async () => {
    mount();
    await select();
    fireEvent.click(screen.getByRole("button", { name: "安全检查并一键接入" }));
    await screen.findByRole("button", { name: "配置已保存 · 可重新应用" });
    mocks.invoke.mockResolvedValue({
      success: true,
      model: "gpt-test",
      message: "调用通过",
    });
    fireEvent.click(screen.getByRole("button", { name: "发送测试消息" }));
    await screen.findByRole("button", { name: "打开目标软件" });
    mocks.invoke.mockRejectedValue("未能打开软件，请从开始菜单手动启动");
    fireEvent.click(screen.getByRole("button", { name: "打开目标软件" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("未能打开软件");
    expect(
      screen.queryByText("正在检查软件安装与后台进程…"),
    ).not.toBeInTheDocument();
    expect(screen.getByText("调用通过")).toBeVisible();
    expect(screen.getByRole("checkbox")).not.toBeChecked();
    expect(mocks.switchModel).toHaveBeenCalledTimes(1);
  });
});
