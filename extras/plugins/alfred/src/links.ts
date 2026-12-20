import { active, activeChanged, layout, list } from "ardia/tabs";
import { registerSlot, unregister, notify } from "ardia/chrome";
import { get, set } from "ardia/storage";
import { dayOf, forgotten, keepsLinks, remembered } from "./pick";
import type { Folder, Saved, Shown } from "./pick";

type Found = { profile: string; folder: string; tabs: Saved[] };
type Kept = { shown: Shown; putAwayOn: number };

export const card = { folder: "", tabs: [] as Saved[] };

let kept: Kept = { shown: {}, putAwayOn: 0 };
let handle: number | null = null;
let showing = "";
let working = false;
let again = false;
const watchers = new Set<() => void>();

export function watchCard(changed: () => void): void {
  watchers.add(changed);
}

function savedLinks(): Found | null {
  const here = active() as { windowId: string; profile: string } | null;
  if (!here) return null;
  const open = layout({ windowId: here.windowId, profile: here.profile }) as {
    tabs: { id: string; groupId: string | null }[];
    groups: Folder[];
  } | null;
  const folder = open?.groups.find((group) => keepsLinks(group.title));
  if (!open || !folder) return null;
  const inside = new Set(open.tabs.filter((tab) => tab.groupId === folder.id).map((tab) => tab.id));
  return { profile: here.profile, folder: folder.title, tabs: (list() as Saved[]).filter((tab) => inside.has(tab.id)) };
}

async function takeDown(): Promise<void> {
  const old = handle;
  handle = null;
  showing = "";
  if (old !== null) await unregister(old);
}

async function refresh(asked: boolean): Promise<void> {
  const now = new Date();
  const today = dayOf(now);
  if (!asked && kept.putAwayOn === today) return takeDown();
  const found = savedLinks();
  const picked = found ? forgotten(found.tabs, kept.shown, now) : [];
  if (!found || picked.length === 0) {
    if (asked) await notify("No forgotten links", "Links show up here when you haven't opened them for 3 days. Keep them in a folder named random, read later or saved.");
    return takeDown();
  }
  kept = { shown: remembered(kept.shown, picked, found.tabs, now), putAwayOn: 0 };
  card.folder = found.folder;
  card.tabs = picked;
  for (const changed of watchers) changed();
  const next = `${found.profile}:${picked.map((tab) => tab.id).join()}`;
  if (next === showing) return;
  await set("links", kept);
  if (handle === null || !showing.startsWith(`${found.profile}:`)) {
    await takeDown();
    handle = await registerSlot({ slot: "sidebar.tabs", key: found.profile, mode: "append", view: "src/card.tsx" });
  }
  showing = next;
}

export async function showLinks(asked = false): Promise<void> {
  if (working) {
    again = true;
    return;
  }
  working = true;
  try {
    await refresh(asked);
  } catch (problem) {
    console.warn("forgotten links", String(problem));
  }
  working = false;
  if (again) {
    again = false;
    await showLinks();
  }
}

export async function putAway(): Promise<void> {
  kept = { ...kept, putAwayOn: dayOf(new Date()) };
  await set("links", kept);
  await takeDown();
}

export async function begin(): Promise<void> {
  const stored = (await get("links")) as Kept | null;
  if (stored && typeof stored === "object" && stored.shown) kept = stored;
  activeChanged.on(() => {
    void showLinks();
  });
  await showLinks();
}
