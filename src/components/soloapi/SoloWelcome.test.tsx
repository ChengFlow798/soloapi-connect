import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { SoloWelcome, targets } from "./SoloWelcome";
vi.mock("./SoloUpdater", () => ({ SoloUpdater: () => null }));
const mocks = vi.hoisted(() => ({ invoke: vi.fn(), login: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mocks.invoke(...args),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async () => () => {},
}));
vi.mock("@/lib/api/relay", () => ({ relayApi: { importSite: mocks.login } }));
vi.mock("@/lib/api/settings", () => ({
  settingsApi: { openExternal: vi.fn() },
}));
const ready = {
  installed: true,
  running: false,
  canConfigure: true,
  message: "已安装且已退出",
  downloadUrl: "https://example.test",
};
const group = {
  id: 21,
  name: "企业 Pro",
  platform: "openai",
  rateMultiplier: 1,
  models: ["gpt-one", "gpt-two"],
  targets: targets.map((t) => t.id),
};
const prepared = {
  providerId: "provider-21",
  sourceApp: "codex",
  models: ["gpt-one", "gpt-two"],
  model: "gpt-one",
  keyCreated: false,
};
const configured = {
  id: "connection-1",
  app: "codex",
  account: "用户 A",
  group: "企业 Pro",
  model: "gpt-one",
  modelCount: 1,
  status: "enabled",
  message: "配置已启用，直接打开使用。",
  running: false,
};
let connections: unknown[];
let catalog: unknown[];
let nextPrepared: typeof prepared;
let readiness: typeof ready;
let launchError: string;
let prepareError: string;
beforeEach(() => {
  vi.resetAllMocks();
  connections = [];
  catalog = [{ id: 1, label: "用户 A", groups: [group], error: null }];
  nextPrepared = { ...prepared };
  readiness = { ...ready };
  launchError = "";
  prepareError = "";
  mocks.login.mockResolvedValue({ relayId: 1 });
  mocks.invoke.mockImplementation(async (command, args) => {
    switch (command) {
      case "soloapi_account_status":
        return [];
      case "soloapi_take_open_intent":
        return null;
      case "soloapi_connections":
        return connections;
      case "soloapi_catalog":
        return catalog;
      case "soloapi_logout":
        catalog = [];
        return;
      case "soloapi_preflight":
        return readiness;
      case "soloapi_config_locations":
        return {
          automaticScan: false,
          choices: [
            {
              directories: ["C:\\fixture"],
              files: [{ path: "C:\\fixture\\settings.json", exists: true }],
              source: "运行时路径",
              needsClientCheck: false,
            },
          ],
          recommended: 0,
          notice: "核对完整路径",
        };
      case "soloapi_confirm_config_location":
        return "confirmed-location";
      case "soloapi_prepare_group":
        if (prepareError) throw prepareError;
        return nextPrepared;
      case "soloapi_connect_client":
        connections = [
          {
            ...configured,
            app: args.app,
            status: args.app === "workbuddy" ? "modelsAdded" : "enabled",
          },
        ];
        return { status: "switched", connectionId: "connection-1" };
      case "soloapi_open_connection":
        if (launchError) throw launchError;
        return;
      case "soloapi_restore":
        connections = [];
        return "原配置已恢复，Key 已保留。";
      default:
        throw new Error(`Unexpected command ${command}`);
    }
  });
});
const calls = (name: string) =>
  mocks.invoke.mock.calls.filter(([command]) => command === name);
async function enter(name = "GPT / Codex") {
  render(<SoloWelcome />);
  await screen.findByText(
    "还没有已保存的接入记录。选择软件完成首次配置，之后会显示在这里。",
  );
  fireEvent.click(
    screen.getByRole("button", { name: new RegExp(name.replace("/", "\\/")) }),
  );
  await screen.findByText("已安装且已退出");
}
async function select(category = "GPT", value = "1:21") {
  fireEvent.click(
    within(screen.getByLabelText("模型大类")).getByRole("button", {
      name: new RegExp(`^${category}`),
    }),
  );
  fireEvent.change(screen.getByLabelText("小分组"), { target: { value } });
  await waitFor(() => expect(calls("soloapi_prepare_group")).toHaveLength(1));
  await waitFor(() =>
    expect(
      screen.getByRole("button", { name: "确认使用此位置" }),
    ).toBeEnabled(),
  );
  fireEvent.click(screen.getByRole("button", { name: "确认使用此位置" }));
  await screen.findByRole("button", { name: "位置已确认 · 可重新核对" });
}

describe("速算通 saved connections and on-demand provisioning", () => {
  it("reclassifies an alias in the open wizard after an online refresh", async () => {
    const online = (id: string) => [
      {
        id: 1,
        label: "用户 A",
        categories: [
          { id: "unknown", label: "待分类" },
          { id: "claude", label: "Claude" },
        ],
        groups: [
          {
            ...group,
            models: ["company-alias"],
            modelCategories: { "company-alias": id },
          },
        ],
      },
    ];
    catalog = online("unknown");
    await enter("Claude Code 命令行版");
    const categoryButton = () =>
      within(screen.getByLabelText("模型大类")).getByRole("button", {
        name: /^Claude/,
      });
    expect(categoryButton()).toBeDisabled();
    catalog = online("claude");
    fireEvent.click(screen.getByRole("button", { name: "刷新分组" }));
    await waitFor(() => expect(categoryButton()).toBeEnabled());
    expect(calls("soloapi_prepare_group")).toHaveLength(0);
    expect(calls("soloapi_connect_client")).toHaveLength(0);
  });
  it("clears a removed custom category without selecting a different model", async () => {
    catalog = [
      {
        id: 1,
        label: "用户 A",
        categories: [{ id: "custom", label: "自定义" }],
        groups: [
          {
            ...group,
            modelCategories: { "gpt-one": "custom", "gpt-two": "custom" },
          },
        ],
      },
    ];
    await enter();
    fireEvent.click(
      within(screen.getByLabelText("模型大类")).getByRole("button", {
        name: /^自定义/,
      }),
    );
    catalog = [
      {
        id: 1,
        label: "用户 A",
        categories: [{ id: "gpt", label: "GPT" }],
        groups: [group],
      },
    ];
    fireEvent.click(screen.getByRole("button", { name: "刷新分组" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "原模型分类已调整",
    );
    expect(
      screen.getByRole("button", { name: "全部可用分组" }),
    ).toHaveAttribute("aria-pressed", "true");
    expect(calls("soloapi_connect_client")).toHaveLength(0);
  });
  it("uses online category metadata for opaque aliases and filters models by target", async () => {
    catalog = [
      {
        id: 1,
        label: "用户 A",
        revision: "online-v1",
        categories: [
          { id: "custom-claude", label: "精选 Claude" },
          { id: "gpt", label: "GPT" },
        ],
        groups: [
          {
            ...group,
            models: ["company-main", "gpt-test"],
            modelCategories: {
              "company-main": "custom-claude",
              "gpt-test": "gpt",
            },
            modelTargets: { "company-main": ["claude"], "gpt-test": ["codex"] },
          },
        ],
        error: null,
      },
    ];
    nextPrepared = {
      ...prepared,
      sourceApp: "claude",
      models: ["company-main"],
      model: "company-main",
      modelCategories: { "company-main": "custom-claude" },
    } as typeof prepared;
    await enter("Claude Code 命令行版");
    fireEvent.click(
      within(screen.getByLabelText("模型大类")).getByRole("button", {
        name: /精选 Claude/,
      }),
    );
    fireEvent.change(screen.getByLabelText("小分组"), {
      target: { value: "1:21" },
    });
    await screen.findByRole("option", { name: "company-main" });
    expect(
      screen.queryByRole("option", { name: "gpt-test" }),
    ).not.toBeInTheDocument();
    expect(screen.getByLabelText("模型")).toHaveValue("company-main");
  });
  it("keeps cached online catalogs read-only", async () => {
    catalog = [
      {
        id: 1,
        label: "用户 A",
        groups: [group],
        stale: true,
        error: "缓存目录仅供查看",
      },
    ];
    await enter();
    expect(screen.getByLabelText("小分组")).toBeDisabled();
    fireEvent.change(screen.getByLabelText("小分组"), {
      target: { value: "1:21" },
    });
    expect(calls("soloapi_prepare_group")).toHaveLength(0);
    expect(screen.getByRole("button", { name: /配置并打开/ })).toBeDisabled();
  });
  it("keeps unclassified and GPT-only groups outside the Claude category", async () => {
    catalog = [
      {
        id: 1,
        label: "用户 A",
        groups: [
          {
            ...group,
            id: 21,
            name: "Claude 已确认",
            models: ["claude-sonnet-test"],
          },
          { ...group, id: 22, name: "待核验分组", models: [] },
          { ...group, id: 23, name: "GPT 专用", models: ["gpt-test"] },
          {
            ...group,
            id: 24,
            name: "混合兼容",
            models: ["gpt-test", "claude-opus-test"],
          },
        ],
        error: null,
      },
    ];
    await enter("Claude Code 命令行版");
    const category = within(screen.getByLabelText("模型大类")).getByRole(
      "button",
      { name: /^Claude/ },
    );
    fireEvent.click(category);
    expect(category).toHaveTextContent("2 个分组可查看");
    const options = within(screen.getByLabelText("小分组"));
    expect(
      options.getByRole("option", { name: /Claude 已确认/ }),
    ).toBeInTheDocument();
    expect(
      options.getByRole("option", { name: /混合兼容/ }),
    ).toBeInTheDocument();
    expect(
      options.queryByRole("option", { name: /待核验分组/ }),
    ).not.toBeInTheDocument();
    expect(
      options.queryByRole("option", { name: /GPT 专用/ }),
    ).not.toBeInTheDocument();
    expect(calls("soloapi_prepare_group")).toHaveLength(0);
    expect(calls("soloapi_connect_client")).toHaveLength(0);
  });
  it("keeps unknown groups accessible in all groups without claiming a category", async () => {
    catalog = [
      {
        id: 1,
        label: "用户 A",
        groups: [{ ...group, models: [] }],
        error: null,
      },
    ];
    await enter();
    expect(
      within(screen.getByLabelText("小分组")).getByRole("option", {
        name: /企业 Pro.*模型待核验/,
      }),
    ).toBeInTheDocument();
    expect(
      within(screen.getByLabelText("模型大类")).getByRole("button", {
        name: /^Claude/,
      }),
    ).toBeDisabled();
    expect(screen.getByText(/1 个分组尚未返回模型信息/)).toBeInTheDocument();
    expect(calls("soloapi_prepare_group")).toHaveLength(0);
    fireEvent.change(screen.getByLabelText("小分组"), {
      target: { value: "1:21" },
    });
    await waitFor(() => expect(calls("soloapi_prepare_group")).toHaveLength(1));
    await screen.findByRole("option", { name: "gpt-one" });
    expect(
      within(screen.getByLabelText("模型大类")).getByRole("button", {
        name: /^GPT/,
      }),
    ).toBeEnabled();
  });
  it("keeps Claude selected when a group's refreshed catalog no longer contains Claude", async () => {
    catalog = [
      {
        id: 1,
        label: "用户 A",
        groups: [{ ...group, models: ["claude-before-refresh"] }],
        error: null,
      },
    ];
    nextPrepared = {
      ...prepared,
      models: ["gpt-only-now"],
      model: "gpt-only-now",
    };
    await enter("Claude Code 命令行版");
    const category = within(screen.getByLabelText("模型大类")).getByRole(
      "button",
      { name: /^Claude/ },
    );
    fireEvent.click(category);
    fireEvent.change(screen.getByLabelText("小分组"), {
      target: { value: "1:21" },
    });
    await screen.findByText(/该分组当前没有 Claude 模型/);
    expect(category).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByLabelText("模型")).toBeDisabled();
    expect(screen.getByLabelText("小分组")).toHaveValue("");
    expect(calls("soloapi_connect_client")).toHaveLength(0);
  });

  it("marks legacy connections as needing a model sync without claiming their old count was verified", async () => {
    connections = [
      {
        ...configured,
        status: "needsModelSync",
        message: "旧记录需要同步",
        modelCount: 1,
      },
    ];
    render(<SoloWelcome />);
    await screen.findByText("模型列表待同步");
    expect(screen.queryByText(/已核对 1 个模型/)).not.toBeInTheDocument();
    expect(calls("soloapi_prepare_group")).toHaveLength(0);
    expect(calls("soloapi_connect_client")).toHaveLength(0);
  });
  it("shows saved enabled configuration independently of process state and opens without configuring", async () => {
    connections = [configured];
    render(<SoloWelcome />);
    await screen.findByText("配置已启用");
    expect(screen.getByText("软件未运行")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /打开使用/ }));
    await waitFor(() =>
      expect(calls("soloapi_open_connection")[0][1]).toEqual({
        id: "connection-1",
      }),
    );
    expect(calls("soloapi_catalog")).toHaveLength(0);
    expect(calls("soloapi_config_locations")).toHaveLength(0);
    expect(calls("soloapi_prepare_group")).toHaveLength(0);
    expect(calls("soloapi_connect_client")).toHaveLength(0);
  });
  it("refreshes saved status without repairing externally changed configuration", async () => {
    connections = [configured];
    render(<SoloWelcome />);
    await screen.findByText("配置已启用");
    connections = [
      {
        ...configured,
        status: "changed",
        running: true,
        message: "配置已改变",
      },
    ];
    fireEvent.click(screen.getByRole("button", { name: /刷新状态/ }));
    await screen.findByText("软件正在运行");
    expect(screen.queryByText("配置已启用")).not.toBeInTheDocument();
    expect(calls("soloapi_connect_client")).toHaveLength(0);
  });
  it("login, catalog refresh and choosing a category do not request a key", async () => {
    await enter();
    fireEvent.click(
      screen.getByRole("button", { name: "更换账号 / 重新登录" }),
    );
    await waitFor(() =>
      expect(mocks.login).toHaveBeenCalledWith("https://susuantoken.com"),
    );
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "刷新分组" })).toBeEnabled(),
    );
    fireEvent.click(screen.getByRole("button", { name: "刷新分组" }));
    await waitFor(() => expect(calls("soloapi_catalog")).toHaveLength(3));
    fireEvent.click(
      within(screen.getByLabelText("模型大类")).getByRole("button", {
        name: /^GPT/,
      }),
    );
    expect(calls("soloapi_prepare_group")).toHaveLength(0);
    expect(calls("relay_refresh")).toHaveLength(0);
  });
  it("requests only the selected account/group then configures and returns to the saved homepage", async () => {
    await enter();
    await select();
    expect(calls("soloapi_prepare_group")[0][1]).toEqual({
      app: "codex",
      relayId: 1,
      groupId: 21,
    });
    fireEvent.change(screen.getByLabelText("模型"), {
      target: { value: "gpt-two" },
    });
    fireEvent.click(screen.getByRole("button", { name: /配置并打开/ }));
    await screen.findByRole("heading", { name: "已配置的软件" });
    expect(calls("soloapi_connect_client")[0][1]).toMatchObject({
      model: "gpt-two",
      locationToken: "confirmed-location",
      providerId: "provider-21",
    });
    expect(calls("soloapi_prepare_group")).toHaveLength(2);
    expect(calls("soloapi_prepare_group")[1][1]).toEqual(
      calls("soloapi_prepare_group")[0][1],
    );
  });
  it.each([
    ["Claude Code 命令行版", "claude"],
    ["Claude Desktop 桌面版", "claude-desktop"],
  ])("writes an explicit selected model for %s", async (name, app) => {
    nextPrepared = {
      ...prepared,
      sourceApp: app,
      models: ["claude-sonnet-4-6", "claude-opus-4-8"],
      model: "claude-sonnet-4-6",
    };
    catalog = [
      {
        id: 1,
        label: "用户 A",
        groups: [{ ...group, models: nextPrepared.models }],
        error: null,
      },
    ];
    await enter(name);
    await select("Claude");
    expect(screen.getByLabelText("模型")).toBeEnabled();
    fireEvent.change(screen.getByLabelText("模型"), {
      target: { value: "claude-opus-4-8" },
    });
    fireEvent.click(screen.getByRole("button", { name: /配置并打开/ }));
    await waitFor(() =>
      expect(calls("soloapi_connect_client")[0][1]).toMatchObject({
        app,
        model: "claude-opus-4-8",
      }),
    );
  });
  it("imports WorkBuddy's full group list across categories, without forcing a selected model", async () => {
    nextPrepared = {
      ...prepared,
      models: ["gpt-one", "claude-sonnet-4-6", "deepseek-test"],
    };
    await enter("WorkBuddy");
    await select();
    expect(screen.queryByLabelText("模型")).not.toBeInTheDocument();
    expect(screen.getByText(/全部 3 个文本模型/)).toBeInTheDocument();
    expect(screen.getByText("deepseek-test")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /配置并打开/ }));
    await screen.findByText("模型已添加");
    expect(screen.queryByText("配置已启用")).not.toBeInTheDocument();
  });
  it("keeps accounts separate when group IDs are equal", async () => {
    catalog = [
      { id: 1, label: "用户 A", groups: [group], error: null },
      { id: 2, label: "用户 B", groups: [group], error: null },
    ];
    await enter();
    await select("GPT", "2:21");
    expect(calls("soloapi_prepare_group")[0][1]).toMatchObject({
      relayId: 2,
      groupId: 21,
    });
  });
  it("does not write or launch after key/model preparation fails", async () => {
    prepareError = "分组暂不可用";
    await enter();
    fireEvent.click(
      within(screen.getByLabelText("模型大类")).getByRole("button", {
        name: /^GPT/,
      }),
    );
    fireEvent.change(screen.getByLabelText("小分组"), {
      target: { value: "1:21" },
    });
    await screen.findByRole("alert");
    expect(screen.getByRole("button", { name: /配置并打开/ })).toBeDisabled();
    expect(calls("soloapi_connect_client")).toHaveLength(0);
    expect(calls("soloapi_open_connection")).toHaveLength(0);
  });
  it("invalidates a prepared group on logout without touching existing client connections", async () => {
    await enter();
    await select();
    fireEvent.click(screen.getByRole("button", { name: "退出登录" }));
    await screen.findByRole("button", { name: "注册或登录速算通" });
    expect(screen.getByLabelText("小分组")).toHaveValue("");
    expect(screen.getByRole("button", { name: /配置并打开/ })).toBeDisabled();
    expect(calls("soloapi_connect_client")).toHaveLength(0);
    expect(calls("soloapi_restore")).toHaveLength(0);
  });
  it("rechecks process exit immediately before writing", async () => {
    await enter();
    await select();
    readiness = {
      ...ready,
      running: true,
      canConfigure: false,
      message: "软件刚刚重新启动，请退出",
    };
    fireEvent.click(screen.getByRole("button", { name: /配置并打开/ }));
    await screen.findByRole("alert");
    expect(calls("soloapi_connect_client")).toHaveLength(0);
  });
  it("retains configured state if launching fails rather than asking to create another key", async () => {
    launchError = "无法启动";
    await enter();
    await select();
    fireEvent.click(screen.getByRole("button", { name: /配置并打开/ }));
    await screen.findByText("配置已启用");
    expect(screen.getByRole("status")).toHaveTextContent("启动暂未完成");
    expect(calls("soloapi_prepare_group")).toHaveLength(2);
  });
  it("does not write if the selected model loses authorization before applying", async () => {
    await enter();
    await select();
    nextPrepared = {
      ...prepared,
      models: ["gpt-replacement"],
      model: "gpt-replacement",
    };
    fireEvent.click(screen.getByRole("button", { name: /配置并打开/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "现有配置未修改",
    );
    expect(calls("soloapi_connect_client")).toHaveLength(0);
    expect(calls("soloapi_open_connection")).toHaveLength(0);
  });
  it("refreshes the selected group's model menu without losing a still-available selection", async () => {
    await enter();
    await select();
    fireEvent.change(screen.getByLabelText("模型"), {
      target: { value: "gpt-two" },
    });
    nextPrepared = { ...prepared, models: ["gpt-one", "gpt-two", "gpt-three"] };
    fireEvent.click(screen.getByRole("button", { name: /重新同步模型列表/ }));
    await screen.findByText(/已获取 3 个可用模型/);
    expect(screen.getByLabelText("模型")).toHaveValue("gpt-two");
    expect(calls("soloapi_connect_client")).toHaveLength(0);
  });
  it("gives outdated Claude Code an official update entry and blocks configuration", async () => {
    readiness = {
      ...ready,
      canConfigure: false,
      message: "完整模型菜单需要 Claude Code 2.1.242 或更新版本",
    };
    render(<SoloWelcome />);
    await screen.findByText(
      "还没有已保存的接入记录。选择软件完成首次配置，之后会显示在这里。",
    );
    fireEvent.click(
      screen.getByRole("button", { name: /Claude Code 命令行版/ }),
    );
    await screen.findByText(/完整模型菜单需要 Claude Code/);
    expect(
      screen.getByRole("link", { name: /前往官方安装页面/ }),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /配置并打开/ })).toBeDisabled();
  });
  it("restores configuration without preparing or revoking a key", async () => {
    await enter();
    fireEvent.click(
      await screen.findByRole("button", { name: "确认使用此位置" }),
    );
    await screen.findByRole("button", { name: "位置已确认 · 可重新核对" });
    fireEvent.click(
      screen.getByRole("button", { name: "恢复首次接入前的配置" }),
    );
    fireEvent.click(screen.getByRole("button", { name: "确认恢复原配置" }));
    await screen.findByText("原配置已恢复，Key 已保留。");
    expect(calls("soloapi_prepare_group")).toHaveLength(0);
  });
});
