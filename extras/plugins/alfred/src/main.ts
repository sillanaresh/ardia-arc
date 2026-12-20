import { command, registerDock, unregister } from "ardia/chrome";
import { begin, showLinks } from "./links";

const PANEL = { id: "alfred.chat", title: "Alfred", edge: "right" as const, view: "src/panel.tsx" };

let panel: number | null = null;
let moving = false;

async function toggle(): Promise<void> {
  if (moving) return;
  moving = true;
  try {
    if (panel === null) panel = await registerDock(PANEL);
    else {
      const open = panel;
      panel = null;
      await unregister(open);
    }
  } finally {
    moving = false;
  }
}

command.on((event: { command: string }) => {
  if (event.command === "alfred.toggle") void toggle();
  else if (event.command === "alfred.links") void showLinks(true);
});

void begin();
