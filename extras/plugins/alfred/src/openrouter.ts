import { hearing } from "./service.ts";
import type { Heard, Turn } from "./claude";
import type { Effort, Model } from "./service";

export const CHAT_ADDRESS = "https://openrouter.ai/api/v1/chat/completions";
export const MODELS_ADDRESS = "https://openrouter.ai/api/v1/models";
export const KEYS_PAGE = "https://openrouter.ai/settings/keys";
export const ANY_FREE: Model = { id: "openrouter:openrouter/free", service: "openrouter", name: "Any free model", about: "OpenRouter picks one that is free", efforts: [], room: 60_000 };

const NOT_CHAT = ["transcribe", "tts", "audio", "realtime", "whisper", "embed", "moderation", "image", "content-safety", "guard"];
const LEAST_ROOM = 16_000;
const MOST_LISTED = 12;
const MOST_ANSWER_TOKENS = 8_000;

type Entry = { [key: string]: unknown };

export function freeModels(body: string): Model[] {
  const entries = hearing(body).data;
  if (!Array.isArray(entries)) return [ANY_FREE];
  const free = entries.filter((entry: Entry) => {
    const id = String(entry?.id ?? "");
    const price = hearing(entry?.pricing);
    return (
      id !== "openrouter/free" &&
      Number(price.prompt ?? 1) === 0 &&
      Number(price.completion ?? 1) === 0 &&
      Number(entry.context_length ?? 0) >= LEAST_ROOM &&
      !NOT_CHAT.some((word) => id.includes(word))
    );
  });
  return [
    ANY_FREE,
    ...free.slice(0, MOST_LISTED).map((entry: Entry) => ({
      id: `openrouter:${entry.id}`,
      service: "openrouter" as const,
      name: String(entry.name || entry.id)
        .replace(/\s*\(free\)/i, "")
        .replace(/^[^:]+:\s*/, ""),
      about: String(entry.id).split("/")[0].replace(/^~/, ""),
      room: (Number(entry.context_length) - 10_000) * 3,
      efforts: Array.isArray(entry.supported_parameters) && entry.supported_parameters.includes("reasoning_effort") ? (["low", "medium", "high"] as const) : [],
    })),
  ];
}

export function chatBody(model: Model, systemPrompt: string, message: string, effort: Effort | null): string {
  const messages: { role: Turn["role"] | "system"; content: string }[] = [
    { role: "system", content: systemPrompt },
    { role: "user", content: message },
  ];
  return JSON.stringify({
    model: model.id.slice("openrouter:".length),
    messages,
    max_tokens: MOST_ANSWER_TOKENS,
    ...(effort ? { reasoning_effort: effort } : {}),
    stream: true,
  });
}

export function hearOpenRouter(line: string): Heard {
  if (!line.startsWith("data:")) return { kind: "other" };
  const payload = line.slice(5).trim();
  if (payload === "[DONE]") return { kind: "finished", finish: { isError: false, text: "", status: null } };
  const said = hearing(payload);
  if (said.error) {
    const error = hearing(said.error);
    return { kind: "finished", finish: { isError: true, text: String(error.message ?? ""), status: typeof error.code === "number" ? error.code : null } };
  }
  const choice = Array.isArray(said.choices) ? hearing(said.choices[0]) : {};
  const text = hearing(choice.delta).content;
  return typeof text === "string" && text ? { kind: "text", text } : { kind: "other" };
}

export function openRouterProblem(status: number | null, body: string): string {
  const error = hearing(hearing(body).error);
  const text = (typeof error.message === "string" ? error.message : body).trim().slice(0, 200);
  if (status === 401 || status === 403) return "OpenRouter didn't accept your key. Check it in Settings, under ⋯ at the top.";
  if (status === 402) return "OpenRouter says this key has no credit for this model. Pick a free one.";
  if (status === 404) return "OpenRouter doesn't offer this model any more. Pick another one below the question box.";
  if (status === 429) return "You've reached OpenRouter's limit for free models. Try again later, or pick another model.";
  if ((status ?? 0) >= 500) return "OpenRouter is busy right now. Try again in a minute.";
  return text && !text.startsWith("<") ? text : "OpenRouter stopped without an answer.";
}
