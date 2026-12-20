import { active, list } from "ardia/tabs";
import { call } from "ardia/browser";
import { spawn, write, closeStdin, kill, output, exit } from "ardia/process";
import { chunk, close as closeFetch, end, fetch } from "ardia/net";
import { get as secretOf, remove as forgetSecret, set as keepSecret } from "ardia/secrets";
import { get, set, path } from "ardia/storage";
import { codexArguments, codexProblem, hearCodex } from "./codex";
import { codexList } from "./codexlist";
import { CHAT_ADDRESS, MODELS_ADDRESS, chatBody, freeModels, hearOpenRouter, openRouterProblem } from "./openrouter";
import { EFFORTS, SERVICE_NAMES, effortFor } from "./service";
import {
  LineSplitter,
  PATIENCE,
  argumentsFor,
  exitProblem,
  hear,
  inputLine,
  modelOf,
  problemOf,
  prompt,
  startProblem,
  systemPrompt,
} from "./claude";
import { Turns, launch } from "./session";
import type { Finish, Page, Turn } from "./claude";
import type { Replayed, Started } from "./session";
import type { Effort, Model, Service } from "./service";

export type Message = Turn & { error?: boolean; pages?: string[] };
export type Tab = { id: string; url: string; title: string; favicon: string | null; active: boolean; asleep: boolean; unloaded: boolean; discarded: boolean; windowId: string; profile: string };

type Output = { id: number; stream: "stdout" | "stderr"; data: string };
type Exited = { id: number; code: number | null; signal: number | null };
type Source = "process" | "net";
type Run = {
  id: number;
  source: Source;
  model: Model;
  status: number | null;
  waiting: boolean;
  stopped: boolean;
  finished: boolean;
  limitRejected: boolean;
  stderr: string;
  splitter: LineSplitter;
  early: Replayed<Output, Exited>[];
};

const SHOW_EVERY_MS = 60;
const MOST_LOADING_MS = 12_000;
const SAVE_AFTER_MS = 400;
const ANSWER_MS = 300_000;
const LIST_MS = 15_000;
const OPENROUTER_KEY = "openrouter";
export const SERVICES: readonly Service[] = ["claude", "codex", "openrouter"];
const hears = { claude: hear, codex: hearCodex, openrouter: hearOpenRouter };
const idle = (model = modelOf(null), source: Source = "process"): Run => ({
  id: 0,
  source,
  model,
  status: null,
  waiting: false,
  stopped: false,
  finished: false,
  limitRejected: false,
  stderr: "",
  splitter: new LineSplitter(),
  early: [],
});

export const chat = {
  messages: [] as Message[],
  busy: false,
  asked: 0,
  asking: "",
  draft: "",
  copied: null as number | null,
  model: modelOf(null),
  effort: "medium" as Effort,
  off: [] as Service[],
  codex: [] as Model[],
  codexNote: "",
  openRouter: [] as Model[],
  hasKey: false,
  aboutMe: "",
  withCurrent: true,
  added: [] as string[],
};

let run = idle();
const turns = new Turns();
const watchers = new Set<() => void>();
let shownAt = 0;
let drawing = false;
let saving: ReturnType<typeof setTimeout> | undefined;

export function watch(changed: () => void): () => void {
  watchers.add(changed);
  return () => watchers.delete(changed);
}

export function changed(): void {
  shownAt = performance.now();
  for (const watcher of watchers) watcher();
}

function changedSoon(): void {
  if (drawing) return;
  drawing = true;
  setTimeout(
    () => {
      drawing = false;
      changed();
    },
    Math.max(0, SHOW_EVERY_MS - (performance.now() - shownAt)),
  );
}

function answer(change: (last: Message) => Message): void {
  const last = chat.messages[chat.messages.length - 1];
  if (last?.role === "assistant") chat.messages = [...chat.messages.slice(0, -1), change(last)];
}

function settle(problem: string | null): void {
  const last = chat.messages[chat.messages.length - 1];
  if (problem && last?.role === "assistant" && !last.text) answer((reply) => ({ ...reply, text: problem, error: true }));
  else if (last?.role === "assistant" && !last.text) chat.messages = chat.messages.slice(0, -1);
  run = idle();
  chat.busy = false;
  changed();
}

function take(line: string): void {
  const heard = hears[run.model.service](line);
  const name = SERVICE_NAMES[run.model.service];
  if (heard.kind === "messageStarted") answer((reply) => ({ ...reply, text: "" }));
  else if (heard.kind === "text") {
    answer((reply) => ({ ...reply, text: reply.text + heard.text }));
    changedSoon();
  } else if (heard.kind === "whole") {
    answer((reply) => ({ ...reply, text: heard.text }));
    changed();
  } else if (heard.kind === "limit") run.limitRejected = run.limitRejected || heard.rejected;
  else if (heard.kind === "retrying" && heard.attempt >= PATIENCE) {
    const halt = halting();
    settle(heard.status === null ? `Alfred couldn't reach ${name}. Check your internet connection.` : `${name} is busy right now. Try again in a minute.`);
    halt();
  } else if (heard.kind === "finished") {
    run.finished = true;
    const { finish } = heard;
    if (!finish.isError && finish.text) answer((reply) => ({ ...reply, text: finish.text }));
    settle(finish.isError ? problemIn(finish) : null);
  }
}

function problemIn(finish: Finish): string {
  if (run.model.service === "codex") return codexProblem(finish.text);
  if (run.model.service === "openrouter") return openRouterProblem(finish.status, finish.text);
  return problemOf(finish, run.limitRejected);
}

function lastWords(): string {
  if (run.model.service === "codex") return codexProblem(run.stderr);
  if (run.model.service === "openrouter") return openRouterProblem(run.status, run.stderr);
  return exitProblem(run.stderr);
}

function halting(): () => void {
  const { id, source } = run;
  return () => {
    if (source === "net") closeFetch(id);
    else kill(id, "term").catch(() => {});
  };
}

function listen(event: Output): void {
  if (event.stream === "stderr") run.stderr = (run.stderr + event.data).slice(-4096);
  else for (const line of run.splitter.push(event.data)) if (run.id === event.id) take(line);
}

function ended(): void {
  for (const line of run.splitter.finish()) take(line);
  if (run.id && !run.finished) settle(run.stopped ? null : lastWords());
}

function arrived(source: Source, event: Output): void {
  if (source !== run.source) return;
  if (run.id !== 0 && event.id === run.id) {
    if (!run.stopped) listen(event);
  } else if (run.waiting) run.early.push({ kind: "output", event });
}

function left(source: Source, event: Exited): void {
  if (source !== run.source) return;
  if (run.id !== 0 && event.id === run.id) ended();
  else if (run.waiting) run.early.push({ kind: "exit", event });
}

output.on((event: Output) => arrived("process", event));
exit.on((event: Exited) => left("process", event));
chunk.on((event: { id: number; data: string }) => arrived("net", { ...event, stream: run.status !== null && run.status >= 300 ? "stderr" : "stdout" }));
end.on((event: { id: number; error: string | null }) => left("net", { id: event.id, code: null, signal: null }));

export function pagesChosen(): Tab[] {
  const here = active() as Tab | null;
  const open = chat.added.length > 0 ? (list() as Tab[]) : [];
  const chosen = chat.added.map((id) => open.find((tab) => tab.id === id)).filter((tab): tab is Tab => !!tab && tab.id !== here?.id);
  return chat.withCurrent && here?.url ? [here, ...chosen] : chosen;
}

export function pagesToAdd(): Tab[] {
  const here = active() as Tab | null;
  return (list() as Tab[]).filter((tab) => tab.url.startsWith("http") && tab.id !== here?.id && tab.windowId === here?.windowId && tab.profile === here?.profile);
}

async function textOf(tab: Tab): Promise<string | null> {
  return ((await call("tabs.markdown", { tab: tab.id })) as { markdown: string | null }).markdown;
}

async function wake(tab: Tab): Promise<void> {
  await call("tabs.navigate", { tab: tab.id, url: tab.url });
  await call("tabs.waitSettled", { tab: tab.id, timeoutMs: MOST_LOADING_MS });
}

async function read(tab: Tab): Promise<Page> {
  const page = { title: tab.title, url: tab.url };
  try {
    let text = await textOf(tab);
    if (text === null && (tab.asleep || tab.unloaded || tab.discarded)) {
      await wake(tab);
      text = await textOf(tab);
    }
    return { ...page, text: text ?? "(Alfred couldn't read this page. It may have no text.)" };
  } catch {
    return { ...page, text: "(Alfred couldn't read this page.)" };
  }
}

export function stop(): void {
  turns.cancel();
  if (run.waiting) return settle(null);
  if (!run.id) return;
  run.stopped = true;
  const halt = halting();
  settle(null);
  halt();
}

export function startAgain(): void {
  stop();
  chat.messages = [];
  chat.copied = null;
  chat.added = [];
  chat.withCurrent = true;
  changed();
}

export async function ask(question: string): Promise<void> {
  const text = question.trim();
  if (!text || chat.busy) return;
  const token = turns.begin();
  const tabs = pagesChosen();
  const asked: Message = { role: "user", text, pages: tabs.map((tab) => tab.title || tab.url) };
  const spoken = chat.messages.filter((message) => !message.error);
  chat.messages = [...chat.messages, asked, { role: "assistant", text: "" }];
  chat.busy = true;
  chat.asked += 1;
  chat.asking = tabs.length > 1 ? `Reading ${tabs.length} pages…` : tabs.length === 1 ? "Reading the page…" : "Thinking…";
  const model = chat.model;
  const source = model.service === "openrouter" ? "net" : "process";
  run = { ...idle(model, source), waiting: true };
  changed();
  try {
    const pages = await Promise.all(tabs.map(read));
    const system = systemPrompt(new Date().toDateString(), chat.aboutMe);
    const message = prompt([...spoken, asked], pages, model.room);
    const started = await launch(turns, token, {
      read: async () => (model.service === "codex" ? (await codexList()).file : model.service === "openrouter" ? secretOf(OPENROUTER_KEY) : null),
      start: (found: unknown) => begin(model, system, message, found),
      kill: (id: number) => {
        if (source === "net") closeFetch(id);
        else kill(id, "kill").catch(() => {});
      },
    });
    if (!started) return;
    chat.asking = "Thinking…";
    changed();
    const early = run.early;
    run = { ...idle(model, source), id: started.id, status: started.status ?? null };
    for (const item of early) {
      if (item.event.id !== started.id) continue;
      if (item.kind === "output") listen(item.event);
      else ended();
    }
    if (run.id !== started.id || source === "net") return;
    await write(started.id, model.service === "codex" ? message : inputLine(message)).catch(() => {});
    closeStdin(started.id);
  } catch (error) {
    if (!turns.live(token)) return;
    const problem = error instanceof Error ? error.message : String(error);
    settle(model.service === "codex" && problem.includes("wasn't found on PATH") ? "Codex isn't installed on this Mac. Pick another model below the question box." : startProblem(problem));
  }
}

async function begin(model: Model, system: string, message: string, found: unknown): Promise<Started> {
  const cwd = path();
  const effort = effortFor(model, chat.effort);
  if (model.service === "claude") return spawn("claude", argumentsFor(model.id, system, effort), { cwd });
  if (model.service === "codex") return spawn("codex", codexArguments(model.id.slice("codex:".length), system, String(found), effort), { cwd });
  if (!found) throw new Error("Alfred needs your OpenRouter key for this model. Add it in Settings, under ⋯ at the top.");
  return fetch(CHAT_ADDRESS, {
    method: "POST",
    headers: { Authorization: `Bearer ${found}`, "Content-Type": "application/json", Accept: "text/event-stream" },
    body: chatBody(model, system, message, effort),
    stream: true,
    timeoutMs: ANSWER_MS,
  }) as Promise<Started>;
}

export async function askAgain(): Promise<void> {
  if (chat.busy) return;
  const at = chat.messages.map((message) => message.role).lastIndexOf("user");
  if (at < 0) return;
  const { text } = chat.messages[at];
  chat.messages = chat.messages.slice(0, at);
  chat.copied = null;
  await ask(text);
}

export function pickModel(model: Model): void {
  chat.model = model;
  set("model", model).catch(() => {});
  changed();
}

export function pickEffort(effort: Effort): void {
  chat.effort = effort;
  set("effort", effort).catch(() => {});
  changed();
}

export function servicesOn(): Service[] {
  return SERVICES.filter((service) => !chat.off.includes(service));
}

function firstOf(service: Service): Model | undefined {
  return service === "claude" ? modelOf(null) : (service === "codex" ? chat.codex : chat.openRouter).find((model) => !model.locked);
}

export function switchService(service: Service): void {
  const turningOff = !chat.off.includes(service);
  const others = servicesOn().filter((other) => other !== service);
  const next = turningOff && chat.model.service === service ? others.map(firstOf).find((model) => model) : chat.model;
  if (!next || (turningOff && others.length === 0)) return;
  chat.off = turningOff ? [...chat.off, service] : chat.off.filter((other) => other !== service);
  set("off", chat.off).catch(() => {});
  pickModel(next);
}

export function findModels(): void {
  if (chat.codex.length === 0) {
    chat.codexNote = "Looking for Codex…";
    codexList()
      .then(({ models }) => {
        chat.codex = models;
        const usable = models.filter((model) => !model.locked);
        if (chat.model.service === "codex") pickModel(usable.find((model) => model.id === chat.model.id) ?? usable[0]);
      })
      .catch((error: unknown) => {
        const problem = error instanceof Error ? error.message : String(error);
        chat.codexNote = problem.includes("wasn't found on PATH") ? "Codex isn't installed on this Mac" : problem;
      })
      .finally(changed);
  }
  if (chat.hasKey && chat.openRouter.length === 0) {
    chat.openRouter = freeModels("");
    fetch(MODELS_ADDRESS, { timeoutMs: LIST_MS })
      .then((reply: { body?: string }) => {
        chat.openRouter = freeModels(reply.body ?? "");
      })
      .catch(() => {})
      .finally(changed);
  }
  changed();
}

export async function saveKey(key: string): Promise<void> {
  if (key.trim()) await keepSecret(OPENROUTER_KEY, key.trim());
  else await forgetSecret(OPENROUTER_KEY);
  chat.hasKey = key.trim().length > 0;
  set("hasKey", chat.hasKey).catch(() => {});
  if (!chat.hasKey) {
    chat.openRouter = [];
    if (chat.model.service === "openrouter") pickModel(modelOf(null));
  }
  changed();
}

export function saveAboutMe(text: string): void {
  chat.aboutMe = text.trim();
  clearTimeout(saving);
  saving = setTimeout(() => {
    set("aboutMe", chat.aboutMe).catch(() => {});
  }, SAVE_AFTER_MS);
}

Promise.all([get("model"), get("aboutMe"), get("hasKey"), get("effort"), get("off")])
  .then(([model, aboutMe, hasKey, effort, off]: unknown[]) => {
    chat.model = modelOf(model);
    chat.effort = EFFORTS.find((known) => known === effort) ?? "medium";
    chat.off = SERVICES.filter((service) => Array.isArray(off) && off.includes(service));
    chat.hasKey = hasKey === true;
    chat.aboutMe = typeof aboutMe === "string" ? aboutMe : "";
    changed();
  })
  .catch(() => {});
