import type { ViewContext } from "ardia/ui";
import { Favicon, Markdown, TextInput } from "ardia/widgets";
import { activeChanged, updated } from "ardia/tabs";
import { writeText } from "ardia/clipboard";
import { ask, changed, chat, pagesChosen, pagesToAdd, pickNextModel, saveAboutMe, startAgain, stop, watch } from "./chat";
import { modelOf } from "./claude";
import type { Message, Tab } from "./chat";

type View = "chat" | "pages" | "about";

const ONE_PAGE = ["Summarise this page", "What matters most here?", "Explain this simply"];
const SEVERAL = ["Compare these pages", "Which one should I pick?", "What do these have in common?"];

function Link(props: { label: string; onPress: () => void }) {
  return (
    <div class="px-2 py-1 rounded-lg text-xs text-muted cursor-pointer hover:bg-foreground/5" onClick={() => props.onPress()}>
      {props.label}
    </div>
  );
}

function Chip(props: { tab: Tab; onDrop: () => void }) {
  return (
    <div class="flex flex-row items-center gap-1 px-2 py-1 rounded-lg bg-foreground/5 min-w-0 max-w-full">
      <Favicon url={props.tab.url} favicon={props.tab.favicon ?? undefined} title={props.tab.title} size={12} />
      <div class="text-xs text-foreground truncate min-w-0">{props.tab.title || props.tab.url}</div>
      <div class="px-1 text-xs text-muted cursor-pointer shrink-0" onClick={() => props.onDrop()}>
        ×
      </div>
    </div>
  );
}

function Said(props: { message: Message; waiting: boolean }) {
  const message = props.message;
  if (message.role === "user") {
    return (
      <div class="flex flex-col items-end gap-1 w-full shrink-0">
        <div class="max-w-[90%] px-3 py-2 rounded-xl bg-foreground/5 text-sm text-foreground">{message.text}</div>
      </div>
    );
  }
  if (!message.text) return <div class="text-sm text-muted shrink-0">Reading…</div>;
  return (
    <div class="flex flex-col gap-1 w-full shrink-0">
      {message.error ? <div class="text-sm text-danger">{message.text}</div> : <Markdown source={message.text} />}
      {message.error || props.waiting ? null : (
        <div class="flex flex-row">
          <div class="text-xs text-muted cursor-pointer rounded hover:text-foreground" onClick={() => writeText(message.text)}>
            Copy
          </div>
        </div>
      )}
    </div>
  );
}

export default function Alfred(_props: {}, cx: ViewContext<{}>) {
  const [view, setView] = cx.useState<View>("chat");
  const [draft, setDraft] = cx.useState<string>("");
  const [about, setAbout] = cx.useState<string>(() => chat.aboutMe);
  const watching = cx.useRef<boolean>(false);
  if (!watching.current) {
    watching.current = true;
    watch(() => cx.notify());
    activeChanged.on(() => cx.notify());
    updated.on(() => cx.notify());
  }
  const pages = pagesChosen();
  const send = (text: string) => {
    if (!text.trim() || chat.busy) return;
    setDraft("");
    setView("chat");
    void ask(text);
  };
  const drop = (tab: Tab) => {
    if (chat.added.includes(tab.id)) chat.added = chat.added.filter((id) => id !== tab.id);
    else chat.withCurrent = false;
    changed();
  };
  const toggle = (tab: Tab) => {
    chat.added = chat.added.includes(tab.id) ? chat.added.filter((id) => id !== tab.id) : [...chat.added, tab.id];
    changed();
  };
  const ideas = pages.length > 1 ? SEVERAL : pages.length === 1 ? [...ONE_PAGE, ...(chat.aboutMe ? ["Does this suit me?"] : [])] : [];

  return (
    <div class="flex flex-col size-full bg-background text-foreground">
      <div class="flex flex-row items-center justify-between px-2 py-1 shrink-0">
        <Link label={modelOf(chat.model).name} onPress={pickNextModel} />
        <div class="flex flex-row items-center">
          <Link label={view === "about" ? "Back" : "About me"} onPress={() => setView(view === "about" ? "chat" : "about")} />
          {chat.messages.length > 0 ? <Link label="New chat" onPress={startAgain} /> : null}
        </div>
      </div>
      {view === "about" ? (
        <div class="flex flex-col flex-1 min-h-0 gap-2 px-3 py-2">
          <div class="text-sm text-foreground">Tell Alfred a little about you, and it can answer things like “Does this job suit me?”</div>
          <TextInput placeholder="For example: product manager, Hyderabad" autoFocus value={about} onChange={(value: string) => setAbout(value)} onSubmit={(value: string) => { saveAboutMe(value); setView("chat"); }} />
          <div class="text-xs text-muted">Press Return to save. It stays on this Mac and is sent to Claude with your questions.</div>
        </div>
      ) : view === "pages" ? (
        <div class="flex flex-col flex-1 min-h-0 gap-1 px-2 py-2 overflow-y-scroll">
          {pagesToAdd().map((tab) => (
            <div key={tab.id} class="flex flex-row items-center gap-2 px-2 py-1 rounded-lg cursor-pointer hover:bg-foreground/5 shrink-0" onClick={() => toggle(tab)}>
              <div class="w-3 text-xs text-accent shrink-0">{chat.added.includes(tab.id) ? "✓" : ""}</div>
              <Favicon url={tab.url} favicon={tab.favicon ?? undefined} title={tab.title} size={14} />
              <div class="text-sm text-foreground truncate min-w-0">{tab.title || tab.url}</div>
            </div>
          ))}
        </div>
      ) : (
        <div class="flex flex-col-reverse flex-1 min-h-0 px-3 py-2 overflow-y-scroll">
          {chat.messages.length > 0 ? (
            <div class="flex flex-col gap-4 shrink-0">
              {chat.messages.map((message, index) => (
                <Said key={index} message={message} waiting={chat.busy && index === chat.messages.length - 1} />
              ))}
            </div>
          ) : (
            <div class="flex flex-col items-start gap-1 shrink-0">
              {ideas.map((idea) => (
                <div key={idea} class="px-3 py-2 rounded-xl bg-foreground/5 text-sm text-foreground cursor-pointer hover:bg-foreground/10" onClick={() => send(idea)}>
                  {idea}
                </div>
              ))}
            </div>
          )}
        </div>
      )}
      <div class="flex flex-col gap-2 p-3 shrink-0">
        <div class="flex flex-row flex-wrap items-center gap-1">
          {pages.map((tab) => (
            <Chip key={tab.id} tab={tab} onDrop={() => drop(tab)} />
          ))}
          {chat.withCurrent ? null : <Link label="+ This page" onPress={() => { chat.withCurrent = true; changed(); }} />}
          <Link label={view === "pages" ? "Done" : "+ Other tabs"} onPress={() => setView(view === "pages" ? "chat" : "pages")} />
        </div>
        <div class="flex flex-row items-center gap-2">
          <div class="flex-1 min-w-0">
            <TextInput placeholder={pages.length > 0 ? "Ask about this…" : "Ask anything…"} autoFocus value={draft} onChange={(value: string) => setDraft(value)} onSubmit={(value: string) => send(value)} />
          </div>
          {chat.busy ? <Link label="Stop" onPress={stop} /> : null}
        </div>
      </div>
    </div>
  );
}
