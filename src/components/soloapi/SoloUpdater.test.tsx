import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SoloUpdater } from "./SoloUpdater";

const mocks = vi.hoisted(() => ({
  invoke: vi.fn(),
  listeners: new Map<string, (event: { payload: unknown }) => void>(),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: mocks.invoke }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(
    async (name: string, fn: (event: { payload: unknown }) => void) => {
      mocks.listeners.set(name, fn);
      return () => mocks.listeners.delete(name);
    },
  ),
}));
const available = {
  status: "available",
  info: {
    currentVersion: "0.2.4-rc.1",
    availableVersion: "0.2.4-rc.2",
    notes: "- 改进模型接入\n- 保留账号和备份",
    pubDate: null,
  },
};
beforeEach(() => {
  vi.resetAllMocks();
  mocks.listeners.clear();
  mocks.invoke.mockResolvedValue(available);
});
afterEach(cleanup);

describe("SoloAPI application updater", () => {
  it("checks at startup, allows postponing, keeps the badge, and reminds on the next launch", async () => {
    const first = render(<SoloUpdater />);
    await screen.findByRole("dialog");
    expect(mocks.invoke).toHaveBeenCalledWith("soloapi_check_update");
    expect(
      mocks.invoke.mock.calls.some(
        ([name]) => name === "soloapi_install_update",
      ),
    ).toBe(false);
    expect(screen.queryByText("跳过此版本")).not.toBeInTheDocument();
    fireEvent.click(
      screen.getByRole("button", { name: "暂不更新", exact: true }),
    );
    await waitFor(() =>
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument(),
    );
    fireEvent.click(
      screen.getByRole("button", { name: /发现新版本 v0.2.4-rc.2/ }),
    );
    await screen.findByRole("dialog");
    first.unmount();
    render(<SoloUpdater />);
    await screen.findByRole("dialog");
    expect(
      mocks.invoke.mock.calls.filter(
        ([name]) => name === "soloapi_check_update",
      ),
    ).toHaveLength(2);
  });
  it("does not show a startup modal when current, and supports manual checks", async () => {
    mocks.invoke.mockResolvedValue({ status: "upToDate" });
    render(<SoloUpdater />);
    const button = await screen.findByRole("button", { name: /检查更新/ });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    fireEvent.click(button);
    await screen.findByText("当前已是最新版本");
  });
  it("a failed background check leaves onboarding usable and manual retry discovers the update", async () => {
    mocks.invoke
      .mockRejectedValueOnce(new Error("offline"))
      .mockResolvedValue(available);
    render(<SoloUpdater />);
    await screen.findByText("暂时无法检查更新，可点击重试");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /检查更新/ }));
    await screen.findByRole("dialog");
  });
  it("only installs the displayed version after a click, locks duplicate clicks, and surfaces signature errors", async () => {
    let fail: (reason: Error) => void = () => {};
    mocks.invoke.mockImplementation(async (name) =>
      name === "soloapi_check_update"
        ? available
        : new Promise((_, reject) => {
            fail = reject;
          }),
    );
    render(<SoloUpdater />);
    const dialog = await screen.findByRole("dialog");
    fireEvent.click(within(dialog).getByRole("button", { name: "立即更新" }));
    await waitFor(() =>
      expect(mocks.invoke).toHaveBeenCalledWith("soloapi_install_update", {
        expectedVersion: "0.2.4-rc.2",
      }),
    );
    expect(
      within(dialog).getByRole("button", { name: "暂不更新", exact: true }),
    ).toBeDisabled();
    await act(async () => {
      mocks.listeners.get("soloapi-update-progress")?.({
        payload: {
          version: "0.2.4-rc.2",
          downloaded: 50,
          total: 100,
          phase: "downloading",
        },
      });
    });
    expect(screen.getByRole("progressbar")).toHaveAttribute("value", "50");
    await act(async () => {
      fail(new Error("签名验证失败，未执行安装"));
    });
    await screen.findByRole("alert");
    expect(screen.getByRole("button", { name: "立即更新" })).toBeEnabled();
    expect(
      mocks.invoke.mock.calls.filter(
        ([name]) => name === "soloapi_install_update",
      ),
    ).toHaveLength(1);
    expect(mocks.listeners.size).toBe(0);
  });
});
