import { act, render, screen, cleanup } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ConfigLocationPanel } from "./ConfigLocationPanel";
const mocks = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: mocks.invoke }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

it("clears a previous scan timeout when background detection recovers", async () => {
  vi.useFakeTimers();
  let recovering = false;
  mocks.invoke.mockImplementation(async (command) => {
    if (command === "soloapi_preflight")
      return {
        installed: true,
        running: true,
        canConfigure: false,
        message: "运行中",
      };
    if (!recovering) throw new Error("检测超时");
    return {
      choices: [],
      recommended: null,
      automaticScan: true,
      notice: "等待软件退出",
    };
  });
  await act(async () => {
    render(
      <ConfigLocationPanel
        app="codex"
        canConfirm={false}
        busy={false}
        token=""
        checkedFiles={[]}
        onConfirmed={vi.fn()}
        onBusy={vi.fn()}
      />,
    );
  });
  expect(screen.getByText(/检测超时/)).toBeInTheDocument();
  recovering = true;
  await act(async () => {
    await vi.advanceTimersByTimeAsync(4000);
  });
  expect(screen.queryByText(/检测超时/)).not.toBeInTheDocument();
  expect(screen.getByText("等待软件退出")).toBeInTheDocument();
});
