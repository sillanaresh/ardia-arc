import { closeStdin, exit, kill, output, spawn } from "ardia/process";
import { path, writeFile } from "ardia/storage";
import { MODEL_LIST_FILE, chatOnlyList, codexModels } from "./codex";
import type { Model } from "./service";

export type CodexList = { models: Model[]; file: string };

const MOST_WAIT_MS = 15_000;
let ready: Promise<CodexList> | null = null;

async function printed(command: string, args: string[]): Promise<string> {
  const heard = new Map<number, string>();
  const ended = new Set<number>();
  let wanted = 0;
  let finish = () => {};
  const stopOutput = output.on((event: { id: number; stream: string; data: string }) => {
    if (event.stream === "stdout" && (!wanted || event.id === wanted)) heard.set(event.id, (heard.get(event.id) ?? "") + event.data);
  });
  const stopExit = exit.on((event: { id: number }) => {
    ended.add(event.id);
    if (event.id === wanted) finish();
  });
  try {
    const { id } = await spawn(command, args, { cwd: path() });
    wanted = id;
    closeStdin(id);
    if (!ended.has(id)) {
      await new Promise<void>((resolve) => {
        finish = resolve;
        setTimeout(resolve, MOST_WAIT_MS);
      });
    }
    if (!ended.has(id)) kill(id, "kill").catch(() => {});
    return heard.get(id) ?? "";
  } finally {
    stopOutput();
    stopExit();
  }
}

async function load(): Promise<CodexList> {
  const [text, everything] = await Promise.all([printed("codex", ["debug", "models"]), printed("codex", ["debug", "models", "--bundled"]).catch(() => "")]);
  const models = codexModels(text, everything);
  const safe = chatOnlyList(text);
  if (!safe || models.length === 0) throw new Error("Codex didn't say which models it has. Open Terminal, type codex, sign in, then try again.");
  await writeFile(MODEL_LIST_FILE, safe);
  return { models, file: `${path()}/files/${MODEL_LIST_FILE}` };
}

export function codexList(): Promise<CodexList> {
  ready ??= load().catch((error) => {
    ready = null;
    throw error;
  });
  return ready;
}
