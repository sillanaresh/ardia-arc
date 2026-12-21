import { command } from "ardia/chrome";
import { openAt, toggle } from "./dock";

command.on((event: { command: string }) => {
  if (event.command === "alfred.toggle") void toggle();
  else if (event.command === "alfred.links") void openAt("links");
});
