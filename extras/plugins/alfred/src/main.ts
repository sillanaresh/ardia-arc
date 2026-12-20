import { command } from "ardia/chrome";
import { openAt, toggle } from "./dock";
import { begin } from "./links";

command.on((event: { command: string }) => {
  if (event.command === "alfred.toggle") void toggle();
  else if (event.command === "alfred.links") void openAt("links");
});

void begin();
