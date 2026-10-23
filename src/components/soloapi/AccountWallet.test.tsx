import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { beforeEach, describe, it, expect, vi } from "vitest";
import { AccountWallet } from "./AccountWallet";
const mocks = vi.hoisted(() => ({
  invoke: vi.fn(),
  purchase: vi.fn(),
  login: vi.fn(),
  listeners: new Map<string, () => void>(),
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...a: unknown[]) => mocks.invoke(...a),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, fn: () => void) => {
    mocks.listeners.set(name, fn);
    return () => mocks.listeners.delete(name);
  }),
}));
vi.mock("@/lib/api/relay", () => ({
  relayApi: { purchase: mocks.purchase, importSite: mocks.login },
}));
const wallet = {
  id: 1,
  label: "测试账户",
  balanceUsd: 0,
  frozenUsd: 0,
  activeSubscriptions: 1,
  state: "subscription",
  error: null,
  checkedAt: 1,
};
beforeEach(() => {
  vi.resetAllMocks();
  mocks.listeners.clear();
  mocks.purchase.mockResolvedValue(undefined);
  mocks.invoke.mockImplementation(async (cmd) =>
    cmd === "soloapi_account_status" ? [wallet] : null,
  );
});
describe("SoloAPI funding guide", () => {
  it("shows an active plan with zero balance and retains account-scoped recharge", async () => {
    render(<AccountWallet />);
    await screen.findByText(/有有效套餐/);
    expect(screen.getByText("$0.00")).toBeInTheDocument();
    expect(screen.queryByText("待充值或开通套餐")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "充值 / 套餐" }));
    expect(mocks.purchase).toHaveBeenCalledWith(1);
  });
  it("refreshes actual funding on a website wake without creating a key", async () => {
    render(<AccountWallet />);
    await screen.findByText("$0.00");
    mocks.invoke.mockImplementation(async (cmd) =>
      cmd === "soloapi_take_open_intent"
        ? "payment"
        : [
            {
              ...wallet,
              balanceUsd: 20,
              activeSubscriptions: 0,
              state: "funded",
            },
          ],
    );
    await waitFor(() =>
      expect(mocks.listeners.has("soloapi-open-requested")).toBe(true),
    );
    mocks.listeners.get("soloapi-open-requested")!();
    await screen.findByText("$20.00");
    expect(
      mocks.invoke.mock.calls.every(([cmd]) =>
        ["soloapi_account_status", "soloapi_take_open_intent"].includes(cmd),
      ),
    ).toBe(true);
  });
  it("keeps an unavailable balance unknown instead of showing zero", async () => {
    mocks.invoke.mockImplementation(async (cmd) =>
      cmd === "soloapi_account_status"
        ? [
            {
              ...wallet,
              balanceUsd: null,
              activeSubscriptions: null,
              state: "unknown",
              error: "暂时无法读取",
            },
          ]
        : null,
    );
    render(<AccountWallet />);
    await screen.findByText("状态待确认");
    expect(screen.queryByText("$0.00")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "刷新余额" })).toBeEnabled();
  });
});
