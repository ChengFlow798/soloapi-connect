import type { TierInfo } from "@/lib/api/relay";

export const groupCategories = [
  { id: "gpt", name: "GPT", description: "GPT / Codex 模型" },
  { id: "claude", name: "Claude", description: "Claude 系列模型" },
  { id: "domestic", name: "国产模型", description: "DeepSeek、Kimi、GLM 等" },
  {
    id: "gemini-grok",
    name: "Gemini / Grok",
    description: "Gemini 与 Grok 文本模型",
  },
  { id: "unknown", name: "待分类", description: "尚未确认模型家族" },
] as const;
export type GroupCategory = (typeof groupCategories)[number]["id"];

export function isTextModel(model: string): boolean {
  const id = model.trim().toLowerCase();
  return (
    Boolean(id) &&
    !/^(gpt-image-|nano-banana|seedance|whisper-|tts-)/.test(id) &&
    !id.includes("embedding") &&
    !id.startsWith("grok-imagine") &&
    !/^gemini-.*(?:flash-image|pro-image)/.test(id)
  );
}

export function modelCategory(
  model: string,
  tier?: Pick<TierInfo, "groupName" | "appId">,
): GroupCategory {
  const id = model
    .trim()
    .toLowerCase()
    .replace(/\[1m\]$/i, "")
    .replace(/^anthropic\//, "");
  if (/^(gpt-|codex-|o[134](?:$|-))/.test(id)) return "gpt";
  if (/^claude-/.test(id)) return "claude";
  if (/^(gemini-|grok(?:$|-))/.test(id)) return "gemini-grok";
  if (
    /^(cn:|deepseek|kimi|moonshot|glm|qwen|qwq|hunyuan|hy\d|mimo|minimax|step-|ernie|doubao|seed-)/.test(
      id,
    )
  )
    return "domestic";
  // Presentation only. Never use this label to select a protocol or authorize a model.
  if (
    /国产|国模|混元|智谱|豆包|kimi|deepseek|glm|mimo|minimax/i.test(
      tier?.groupName ?? "",
    )
  )
    return "domestic";
  if (tier?.appId === "claude" || tier?.appId === "claude-desktop")
    return "claude";
  if (tier?.appId === "gemini" || tier?.appId === "grokbuild")
    return "gemini-grok";
  return "unknown";
}

export function tierModels(tier: TierInfo): string[] {
  return Array.from(
    new Set(tier.models.length ? tier.models : tier.model ? [tier.model] : []),
  ).filter(isTextModel);
}

export function modelsInCategory(
  tier: TierInfo,
  category: GroupCategory,
): string[] {
  return tierModels(tier).filter(
    (model) => modelCategory(model, tier) === category,
  );
}
