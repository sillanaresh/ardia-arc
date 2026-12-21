import { active, layout, list } from "ardia/tabs";
import { inFolders, unopened } from "./pick";
import type { Folder, Forgotten, Saved } from "./pick";

export function everyForgotten(): { hasFolders: boolean; tabs: Forgotten[] } {
  const here = active() as { windowId: string; profile: string } | null;
  const open = here && (layout({ windowId: here.windowId, profile: here.profile }) as {
    tabs: { id: string; groupId: string | null }[];
    groups: Folder[];
  } | null);
  if (!open || open.groups.length === 0) return { hasFolders: false, tabs: [] };
  return { hasFolders: true, tabs: unopened(inFolders(list() as Saved[], open.tabs, open.groups), new Date()) };
}
