import type { ViewContext } from "ardia/ui";
import { Favicon } from "ardia/widgets";
import { activate } from "ardia/tabs";
import { card, putAway, watchCard } from "./links";
import { since } from "./pick";

export default function ForgottenLinks(_props: {}, cx: ViewContext<{}>) {
  const watching = cx.useRef<boolean>(false);
  if (!watching.current) {
    watching.current = true;
    watchCard(() => cx.notify());
  }
  const now = new Date();
  return (
    <div class="flex flex-col gap-1 mx-2 mt-2 mb-2 p-2 rounded-xl bg-foreground/5 shrink-0">
      <div class="flex flex-row items-center justify-between px-1">
        <div class="text-xs font-semibold text-muted truncate">{`Forgotten in ${card.folder}`}</div>
        <div class="px-1 text-xs text-muted cursor-pointer rounded hover:bg-foreground/10" onClick={() => putAway()}>
          Hide
        </div>
      </div>
      {card.tabs.map((tab) => (
        <div
          key={tab.id}
          class="flex flex-row items-center gap-2 px-1 py-1 rounded-lg cursor-pointer hover:bg-foreground/5"
          onClick={() => activate(tab.id)}
        >
          <Favicon url={tab.url} favicon={tab.favicon ?? undefined} title={tab.title} size={14} />
          <div class="flex flex-col flex-1 min-w-0">
            <div class="text-xs text-foreground truncate">{tab.title || tab.url}</div>
            <div class="text-[10px] text-muted truncate">{`Last opened ${since(tab.lastActiveAt, now)}`}</div>
          </div>
        </div>
      ))}
    </div>
  );
}
