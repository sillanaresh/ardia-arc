import { registerDock, unregister } from "ardia/chrome";

export type View = "chat" | "pages" | "links" | "settings";

const PANEL = { id: "alfred.chat", title: "Alfred", edge: "right" as const, view: "src/panel.tsx", bare: true };

export const shown = { view: "chat" as View };

let panel: number | null = null;
let moving = false;
const watchers = new Set<() => void>();
const closers = new Set<() => void>();

export function watchView(changed: () => void): void {
  watchers.add(changed);
}

export function whenClosed(closed: () => void): void {
  closers.add(closed);
}

export function show(view: View): void {
  shown.view = view;
  for (const changed of watchers) changed();
}

async function move(open: boolean): Promise<void> {
  if (moving || open === (panel !== null)) return;
  moving = true;
  try {
    if (open) panel = await registerDock(PANEL);
    else if (panel !== null) {
      const closing = panel;
      panel = null;
      await unregister(closing);
      for (const closed of closers) closed();
    }
  } finally {
    moving = false;
  }
}

export function openAt(view: View): Promise<void> {
  show(view);
  return move(true);
}

export function close(): Promise<void> {
  return move(false);
}

export function toggle(): Promise<void> {
  if (panel !== null && shown.view !== "links") return close();
  return openAt("chat");
}
