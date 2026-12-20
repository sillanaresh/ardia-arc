export type Service = "claude" | "codex" | "openrouter";
export type Model = { id: string; service: Service; name: string; about: string; light?: boolean; room?: number };

export const SERVICE_NAMES: { [service in Service]: string } = { claude: "Claude", codex: "Codex", openrouter: "OpenRouter" };

type Fields = { [key: string]: unknown };

export function hearing(raw: unknown): Fields {
  let value = raw;
  if (typeof raw === "string") {
    try {
      value = JSON.parse(raw);
    } catch {
      return {};
    }
  }
  return value !== null && typeof value === "object" && !Array.isArray(value) ? (value as Fields) : {};
}
