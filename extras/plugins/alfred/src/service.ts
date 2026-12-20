export type Service = "claude" | "codex" | "openrouter";
export type Model = { id: string; service: Service; name: string; about: string; efforts: readonly Effort[]; locked?: boolean; room?: number };
export type Effort = (typeof EFFORTS)[number];

export const EFFORTS = ["low", "medium", "high", "max"] as const;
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

export function effortsIn(listed: unknown): Effort[] {
  return Array.isArray(listed) ? EFFORTS.filter((effort) => listed.includes(effort)) : [];
}

export function effortFor(model: Model, wanted: Effort): Effort | null {
  const allowed = EFFORTS.slice(0, EFFORTS.indexOf(wanted) + 1).filter((effort) => model.efforts.includes(effort));
  return allowed[allowed.length - 1] ?? null;
}
