import { effortsIn, hearing } from "./service.ts";
import type { Heard } from "./claude";
import type { Effort, Model } from "./service";

const SWITCHED_OFF = [
  "shell_tool",
  "unified_exec",
  "view_image",
  "apps",
  "plugins",
  "hooks",
  "memories",
  "goals",
  "multi_agent",
  "image_generation",
  "computer_use",
  "browser_use",
  "skill_search",
  "tool_suggest",
  "sleep_tool",
];
const TOOL_SETTINGS = ["tool_mode", "apply_patch_tool_type", "multi_agent_version"];
const TOOL_LISTS = ["experimental_supported_tools"];
const FAMILIES = [
  { name: "luna", about: "Fastest, good for most pages" },
  { name: "sol", about: "Smarter, a little slower" },
  { name: "astra", about: "Smartest, uses more of your plan" },
];
const MOST_UNKNOWN = 3;
export const MODEL_LIST_FILE = "codex-models.json";

type Entry = { [key: string]: unknown };

function listIn(printed: string): { models: Entry[] } | null {
  const start = printed.indexOf("{");
  if (start < 0) return null;
  try {
    const list = JSON.parse(printed.slice(start));
    return Array.isArray(list?.models) && list.models.length > 0 ? list : null;
  } catch {
    return null;
  }
}

function offered(printed: string): Entry[] {
  const place = (entry: Entry) => (typeof entry.priority === "number" ? entry.priority : Number.MAX_SAFE_INTEGER);
  return (listIn(printed)?.models ?? [])
    .filter((entry) => entry.visibility === "list" && typeof entry.slug === "string" && entry.slug)
    .sort((a, b) => place(a) - place(b));
}

function newestOf(family: string, entries: readonly Entry[]): Entry | undefined {
  const versionOf = (entry: Entry) => new RegExp(`^gpt-(\\d+)(?:\\.(\\d+))?-${family}$`).exec(String(entry.slug));
  return entries
    .flatMap((entry) => {
      const version = versionOf(entry);
      return version ? [{ entry, major: Number(version[1]), minor: Number(version[2] ?? 0) }] : [];
    })
    .sort((a, b) => b.major - a.major || b.minor - a.minor)[0]?.entry;
}

function codexModel(entry: Entry, about: string): Model {
  const levels = Array.isArray(entry.supported_reasoning_levels) ? entry.supported_reasoning_levels : [];
  return {
    id: `codex:${entry.slug}`,
    service: "codex",
    name: String(entry.display_name || entry.slug).replace(/-(?=[A-Z])/g, " "),
    about,
    efforts: effortsIn(levels.map((level: Entry) => level?.effort)),
  };
}

export function codexModels(printed: string, everything = ""): Model[] {
  const mine = offered(printed);
  const all = offered(everything);
  const newest = FAMILIES.flatMap(({ name, about }) => {
    const usable = newestOf(name, mine);
    const entry = usable ?? newestOf(name, all);
    return entry ? [{ ...codexModel(entry, about), ...(usable ? {} : { locked: true }) }] : [];
  });
  return newest.some((model) => !model.locked) ? newest : mine.slice(0, MOST_UNKNOWN).map((entry) => codexModel(entry, "Uses your ChatGPT plan"));
}

export function chatOnlyList(printed: string): string | null {
  const list = listIn(printed);
  if (!list) return null;
  const models = list.models.map((entry) => ({
    ...entry,
    ...Object.fromEntries(TOOL_SETTINGS.map((key) => [key, null])),
    ...Object.fromEntries(TOOL_LISTS.map((key) => [key, []])),
  }));
  return JSON.stringify({ ...list, models });
}

export function tomlText(text: string): string {
  const short: { [c: string]: string } = { '"': '\\"', "\\": "\\\\", "\n": "\\n", "\r": "\\r", "\t": "\\t" };
  const safe = text.replace(/["\\\u0000-\u001f\u007f]/g, (c) => short[c] ?? `\\u${c.charCodeAt(0).toString(16).toUpperCase().padStart(4, "0")}`);
  return `"${safe}"`;
}

export function codexArguments(model: string, systemPrompt: string, modelList: string, effort: Effort | null): string[] {
  const settings = [
    `model_catalog_json=${tomlText(modelList)}`,
    'default_permissions="alfred"',
    'permissions.alfred.filesystem={":minimal"="read"}',
    "skills.include_instructions=false",
    "mcp_servers={}",
    "project_doc_max_bytes=0",
    "include_environment_context=false",
    "include_permissions_instructions=false",
    "include_collaboration_mode_instructions=false",
    "include_apps_instructions=false",
    "analytics.enabled=false",
    'web_search="disabled"',
    ...(effort ? [`model_reasoning_effort="${effort}"`] : []),
    `instructions=${tomlText(systemPrompt)}`,
  ];
  return [
    "exec",
    "--json",
    "--ephemeral",
    "--skip-git-repo-check",
    "--ignore-user-config",
    "--ignore-rules",
    "--strict-config",
    "--model",
    model,
    ...SWITCHED_OFF.flatMap((feature) => ["--disable", feature]),
    ...settings.flatMap((setting) => ["-c", setting]),
    "-",
  ];
}

export function hearCodex(line: string): Heard {
  const said = hearing(line);
  const item = hearing(said.item);
  const message = typeof said.message === "string" ? said.message : "";
  if (said.type === "item.completed" && item.type === "agent_message" && typeof item.text === "string") return { kind: "whole", text: item.text };
  if (said.type === "error") {
    if (!message.startsWith("Reconnecting")) return { kind: "other" };
    const offline = /waiting for network/i.test(message);
    return { kind: "retrying", attempt: offline ? Number.MAX_SAFE_INTEGER : 0, status: offline ? null : 503 };
  }
  if (said.type === "turn.completed") return { kind: "finished", finish: { isError: false, text: "", status: null } };
  if (said.type === "turn.failed") {
    const problem = hearing(said.error).message;
    return { kind: "finished", finish: { isError: true, text: typeof problem === "string" ? problem : "", status: null } };
  }
  return { kind: "other" };
}

function readable(message: string): string {
  let text = message.trim();
  const said = hearing(text);
  const inner = said.detail ?? hearing(said.error).message ?? said.message;
  if (typeof inner === "string") text = inner;
  return text.split(", url: ")[0].trim().slice(0, 200);
}

export function codexProblem(message: string): string {
  const text = message.toLowerCase();
  const has = (...parts: string[]) => parts.some((part) => text.includes(part));
  if (has("usage limit")) {
    const when = /try again at ([^\n]*)/i.exec(message)?.[1].replace(/[.\s]+$/, "");
    return `You've reached your ChatGPT plan's limit.${when ? ` Try again at ${when}.` : ""}`;
  }
  if (has("unauthorized", "not logged in", "sign in again", "signing in again", "codex login", "refresh token")) {
    return "Codex isn't signed in. Open Terminal, type codex login, sign in, then ask again.";
  }
  if (has("model is not supported", "not supported when using codex", "model_not_found", "does not exist")) {
    return "Your ChatGPT plan doesn't offer this model. Pick another one below the question box.";
  }
  if (has("high demand", "overloaded", "429", "rate limit", "internal server error") || /status 5\d\d/.test(text)) return "Codex is busy right now. Try again in a minute.";
  if (has("unexpected argument", "unknown feature flag", "unknown configuration field", "unrecognized subcommand")) {
    return "This version of Codex doesn't know a setting Alfred uses to keep it to chat only. Update Codex, or pick a Claude model.";
  }
  return readable(message) || "Codex stopped without an answer.";
}
