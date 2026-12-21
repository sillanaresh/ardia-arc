import { active, layout, list } from "ardia/tabs";
import { keepsLinks, unopened } from "./pick";
import type { Folder, Saved } from "./pick";

export function everyForgotten(): { folder: string | null; tabs: Saved[] } {
  const here = active() as { windowId: string; profile: string } | null;
  const open = here && (layout({ windowId: here.windowId, profile: here.profile }) as {
    tabs: { id: string; groupId: string | null }[];
    groups: Folder[];
  } | null);
  const folder = open?.groups.find((group) => keepsLinks(group.title));
  if (!open || !folder) return { folder: null, tabs: [] };
  const inside = new Set(open.tabs.filter((tab) => tab.groupId === folder.id).map((tab) => tab.id));
  return { folder: folder.title, tabs: unopened((list() as Saved[]).filter((tab) => inside.has(tab.id)), new Date()) };
}
