import { describe, expect, it } from "vitest";
import type { TierInfo } from "@/lib/api/relay";
import {
  isTextModel,
  modelCategory,
  modelsInCategory,
} from "./groupCategories";

describe("SoloAPI model categories", () => {
  it("does not guess GPT for unknown model aliases", () => {
    expect(modelCategory("company-private-alias")).toBe("unknown");
  });
  it("recognizes namespaced Claude routes supported by Desktop", () => {
    expect(modelCategory("anthropic/claude-sonnet-4-6")).toBe("claude");
    expect(modelCategory("ANTHROPIC/CLAUDE-OPUS-4-8[1M]")).toBe("claude");
  });
  it("classifies the OpenAI-hosted domestic catalog by model, not hosting platform", () => {
    expect(
      modelCategory("cn:kimi-k3-1", { appId: "codex", groupName: "国模特惠" }),
    ).toBe("domestic");
    expect(modelCategory("deepseek-v4-pro")).toBe("domestic");
    expect(modelCategory("gpt-6-astra")).toBe("gpt");
  });
  it("offers a mixed group in each matching category without changing its identity", () => {
    const tier = {
      providerId: "same-key",
      appId: "codex",
      groupName: "混合",
      model: "gpt-example",
      models: ["gpt-example", "claude-example", "kimi-k3"],
    } as TierInfo;
    expect(modelsInCategory(tier, "claude")).toEqual(["claude-example"]);
    expect(modelsInCategory(tier, "domestic")).toEqual(["kimi-k3"]);
    expect(tier.providerId).toBe("same-key");
  });
  it("does not offer image, embedding or video models to text clients", () => {
    for (const id of [
      "gpt-image-2",
      "nano-banana-pro",
      "gemini-embedding-001",
      "gemini-3.1-flash-image-preview",
      "grok-imagine-video",
    ])
      expect(isTextModel(id)).toBe(false);
    expect(isTextModel("gemini-3.1-pro-preview")).toBe(true);
  });
});
