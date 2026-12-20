import { registerDock, unregister } from "ardia/chrome";

const PANEL = { id: "alfred.chat", title: "Alfred", edge: "right" as const, view: "src/panel.tsx", bare: true };

let panel: number | null = null;
let moving = false;

async function move(open: boolean): Promise<void> {
  if (moving || open === (panel !== null)) return;
  moving = true;
  try {
    if (open) panel = await registerDock(PANEL);
    else if (panel !== null) {
      const shown = panel;
      panel = null;
      await unregister(shown);
    }
  } finally {
    moving = false;
  }
}

export function toggle(): Promise<void> {
  return move(panel === null);
}

export function close(): Promise<void> {
  return move(false);
}
