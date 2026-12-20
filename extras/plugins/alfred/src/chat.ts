import { active, list } from "ardia/tabs";
import { call } from "ardia/browser";
import { spawn, write, closeStdin, kill, output, exit } from "ardia/process";
import { get, set, path } from "ardia/storage";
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
import type { Page, Turn } from "./claude";
import type { Replayed } from "./session";

export type Message = Turn & { error?: boolean; pages?: string[] };
export type Tab = { id: string; url: string; title: string; favicon: string | null; active: boolean; asleep: boolean; unloaded: boolean; discarded: boolean; windowId: string; profile: string };

type Output = { id: number; stream: "stdout" | "stderr"; data: string };
type Exited = { id: number; code: number | null; signal: number | null };
type Run = {
  id: number;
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
const idle = (): Run => ({
  id: 0,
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
  asking: "",
  draft: "",
  copied: null as number | null,
  model: modelOf(null).id,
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
  const heard = hear(line);
  if (heard.kind === "messageStarted") answer((reply) => ({ ...reply, text: "" }));
  else if (heard.kind === "text") {
    answer((reply) => ({ ...reply, text: reply.text + heard.text }));
    changedSoon();
  } else if (heard.kind === "limit") run.limitRejected = run.limitRejected || heard.rejected;
  else if (heard.kind === "retrying" && heard.attempt >= PATIENCE) {
    const id = run.id;
    settle(heard.status === null ? "Alfred couldn't reach Claude. Check your internet connection." : "Claude is busy right now. Try again in a minute.");
    kill(id, "term").catch(() => {});
  } else if (heard.kind === "finished") {
    run.finished = true;
    const { finish } = heard;
    if (!finish.isError && finish.text) answer((reply) => ({ ...reply, text: finish.text }));
    settle(finish.isError ? problemOf(finish, run.limitRejected) : null);
  }
}

function listen(event: Output): void {
  if (event.stream === "stderr") run.stderr = (run.stderr + event.data).slice(-4096);
  else for (const line of run.splitter.push(event.data)) if (run.id === event.id) take(line);
}

function ended(): void {
  for (const line of run.splitter.finish()) take(line);
  if (run.id && !run.finished) settle(run.stopped ? null : exitProblem(run.stderr));
}

output.on((event: Output) => {
  if (run.id !== 0 && event.id === run.id) {
    if (!run.stopped) listen(event);
  } else if (run.waiting) run.early.push({ kind: "output", event });
});
exit.on((event: Exited) => {
  if (run.id !== 0 && event.id === run.id) ended();
  else if (run.waiting) run.early.push({ kind: "exit", event });
});

export function pagesChosen(): Tab[] {
  const here = active() as Tab | null;
  const open = list() as Tab[];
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
  const id = run.id;
  settle(null);
  kill(id, "term").catch(() => {});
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
  chat.asking = tabs.length > 1 ? `Reading ${tabs.length} pages…` : tabs.length === 1 ? "Reading the page…" : "Thinking…";
  run = { ...idle(), waiting: true };
  changed();
  try {
    const pages = await Promise.all(tabs.map(read));
    const started = await launch(turns, token, {
      read: async () => path(),
      start: (folder: unknown) =>
        spawn("claude", argumentsFor(chat.model, systemPrompt(new Date().toDateString(), chat.aboutMe)), { cwd: String(folder) }),
      kill: (id: number) => {
        kill(id, "kill").catch(() => {});
      },
    });
    if (!started) return;
    chat.asking = "Thinking…";
    changed();
    const early = run.early;
    run = { ...idle(), id: started.id };
    for (const item of early) {
      if (item.event.id !== started.id) continue;
      if (item.kind === "output") listen(item.event);
      else ended();
    }
    if (run.id !== started.id) return;
    await write(started.id, inputLine(prompt([...spoken, asked], pages)));
    closeStdin(started.id);
  } catch (error) {
    if (turns.live(token)) settle(startProblem(error instanceof Error ? error.message : String(error)));
  }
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

export function pickModel(id: string): void {
  chat.model = modelOf(id).id;
  set("model", chat.model).catch(() => {});
  changed();
}

export function saveAboutMe(text: string): void {
  chat.aboutMe = text.trim();
  clearTimeout(saving);
  saving = setTimeout(() => {
    set("aboutMe", chat.aboutMe).catch(() => {});
  }, SAVE_AFTER_MS);
}

Promise.all([get("model"), get("aboutMe")])
  .then(([model, aboutMe]: unknown[]) => {
    chat.model = modelOf(model).id;
    chat.aboutMe = typeof aboutMe === "string" ? aboutMe : "";
    changed();
  })
  .catch(() => {});
