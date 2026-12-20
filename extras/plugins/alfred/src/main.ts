import { command } from "ardia/chrome";
import { toggle } from "./dock";
import { begin, showLinks } from "./links";

command.on((event: { command: string }) => {
  if (event.command === "alfred.toggle") void toggle();
  else if (event.command === "alfred.links") void showLinks(true);
});

void begin();
