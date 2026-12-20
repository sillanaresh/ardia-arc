import type { ViewContext } from "ardia/ui";
import { Favicon, FollowScroll, Icon, IconButton, Markdown, TextInput } from "ardia/widgets";
import { activeChanged, open, updated } from "ardia/tabs";
import { writeText } from "ardia/clipboard";
import { ask, askAgain, changed, chat, findModels, pagesChosen, pagesToAdd, pickModel, saveAboutMe, saveKey, startAgain, stop, watch } from "./chat";
import { MODELS } from "./claude";
import { close } from "./dock";
import { showLinks } from "./links";
import { KEYS_PAGE } from "./openrouter";
import { SERVICE_NAMES } from "./service";
import type { Message, Tab } from "./chat";
import type { Model } from "./service";

type View = "chat" | "pages" | "more";
type Idea = { text: string; icon: string };

const ONE_PAGE: Idea[] = [
  { text: "Summarise this page", icon: "text.alignleft" },
  { text: "What matters most here?", icon: "star" },
  { text: "Explain this simply", icon: "lightbulb" },
];
const SUITS_ME: Idea = { text: "Does this suit me?", icon: "person" };
const SEVERAL: Idea[] = [
  { text: "Compare these pages", icon: "rectangle.split.2x1" },
  { text: "Which one should I pick?", icon: "checkmark.circle" },
  { text: "What do these have in common?", icon: "link" },
];
const COPIED_MS = 1400;

const nameOf = (tab: Tab): string => tab.title || tab.url;

function greeting(hour: number): string {
  if (hour >= 5 && hour < 12) return "Good morning";
  return hour >= 12 && hour < 17 ? "Good afternoon" : "Good evening";
}

function reading(pages: Tab[]): string {
  if (pages.length === 0) return "Not reading any page";
  return pages.length === 1 ? `Reading ${nameOf(pages[0])}` : `Reading ${pages.length} pages`;
}

function Quiet(props: { label: string; onPress: () => void }) {
  return (
    <div class="flex items-center h-[26px] px-2 rounded-lg text-xs text-ink/60 cursor-pointer shrink-0 hover:bg-ink/5 hover:text-ink" onClick={() => props.onPress()}>
      {props.label}
    </div>
  );
}

function Header(props: { pages: Tab[]; view: View; setView: (view: View) => void }) {
  const chatting = props.view === "chat";
  return (
    <div class="flex flex-row items-center gap-[10px] pl-3 pr-2 pt-3 pb-2 shrink-0">
      <div class="flex items-center justify-center size-[34px] rounded-full bg-ink shrink-0">
        <Icon name="ardia.alfred" size={23} color="elevated" />
      </div>
      <div class="flex flex-col flex-1 min-w-0">
        <div class="text-[15px] leading-tight font-semibold text-ink">Alfred</div>
        <div class="text-xs text-ink/60 truncate">{reading(props.pages)}</div>
      </div>
      <div class="flex flex-row items-center shrink-0">
        {chatting && chat.messages.length > 0 ? <IconButton name="square.and.pencil" label="New chat" onPress={startAgain} /> : null}
        {chatting ? (
          <IconButton name="ellipsis" label="More" onPress={() => props.setView("more")} />
        ) : (
          <IconButton name="chevron.left" label="Back to the chat" onPress={() => props.setView("chat")} />
        )}
        <IconButton name="xmark" label="Close Alfred" onPress={() => close()} />
      </div>
    </div>
  );
}

function Welcome(props: { ideas: Idea[]; onPick: (text: string) => void }) {
  return (
    <div class="flex flex-col flex-1 min-h-0 justify-end px-2 pb-3 overflow-hidden">
      <div class="flex flex-col gap-[2px] px-3 pb-4 text-[20px] leading-tight font-semibold shrink-0">
        <div class="text-ink/50">{`${greeting(new Date().getHours())}.`}</div>
        <div class="text-ink">What would you like to know?</div>
      </div>
      {props.ideas.map((idea) => (
        <div key={idea.text} class="flex flex-row items-center gap-3 h-[42px] px-3 rounded-[11px] cursor-pointer shrink-0 hover:bg-ink/5" onClick={() => props.onPick(idea.text)}>
          <Icon name={idea.icon} size={16} color="ink" />
          <div class="text-sm font-medium text-ink truncate min-w-0">{idea.text}</div>
        </div>
      ))}
    </div>
  );
}

function Said(props: { message: Message; newest: boolean; copied: boolean; onCopy: () => void }) {
  const message = props.message;
  if (message.role === "user") {
    return (
      <div class="flex flex-col items-end w-full shrink-0">
        <div class="max-w-[86%] px-[13px] py-2 rounded-[15px] bg-ink text-[14px] leading-[21px] text-elevated">{message.text}</div>
      </div>
    );
  }
  const writing = props.newest && chat.busy;
  if (!message.text) return <div class="px-1 text-sm text-ink/60 shrink-0">{chat.asking}</div>;
  return (
    <div class="flex flex-col gap-2 w-full px-1 shrink-0">
      {message.error ? <div class="text-sm text-ink">{message.text}</div> : <Markdown source={message.text} onLink={(url: string) => void open(url)} />}
      {writing ? null : (
        <div class="flex flex-row ml-[-7px]">
          {message.error ? null : <IconButton name={props.copied ? "checkmark" : "doc.on.doc"} label={props.copied ? "Copied" : "Copy"} onPress={props.onCopy} />}
          {props.newest ? <IconButton name="arrow.clockwise" label="Ask again" onPress={() => askAgain()} /> : null}
        </div>
      )}
    </div>
  );
}

function Talk() {
  const last = chat.messages.length - 1;
  const copy = (index: number) => {
    void writeText(chat.messages[index].text);
    chat.copied = index;
    changed();
    setTimeout(() => {
      if (chat.copied !== index) return;
      chat.copied = null;
      changed();
    }, COPIED_MS);
  };
  return (
    <FollowScroll class="flex-1 min-h-0 px-3 py-2" jump={chat.asked}>
      <div class="flex flex-col gap-4 shrink-0">
        {chat.messages.map((message, index) => (
          <Said key={index} message={message} newest={index === last} copied={chat.copied === index} onCopy={() => copy(index)} />
        ))}
      </div>
    </FollowScroll>
  );
}

function Pages(props: { onDone: () => void }) {
  const tabs = pagesToAdd();
  const flip = (tab: Tab) => {
    chat.added = chat.added.includes(tab.id) ? chat.added.filter((id) => id !== tab.id) : [...chat.added, tab.id];
    changed();
  };
  return (
    <div class="flex flex-col flex-1 min-h-0">
      <div class="flex flex-row items-center justify-between pl-4 pr-3 py-1 shrink-0">
        <div class="text-sm font-semibold text-ink">{tabs.length > 0 ? "Ask about more tabs" : "No other tabs are open"}</div>
        <Quiet label="Done" onPress={props.onDone} />
      </div>
      <div class="flex flex-col flex-1 min-h-0 px-2 pb-2 overflow-y-scroll">
        {tabs.map((tab) => (
          <div key={tab.id} class="flex flex-row items-center gap-[10px] h-[36px] px-2 rounded-[10px] cursor-pointer shrink-0 hover:bg-ink/5" onClick={() => flip(tab)}>
            <Favicon url={tab.url} favicon={tab.favicon ?? undefined} title={tab.title} size={16} />
            <div class="flex-1 text-sm text-ink truncate min-w-0">{nameOf(tab)}</div>
            {chat.added.includes(tab.id) ? <Icon name="checkmark" size={12} color="ink" /> : null}
          </div>
        ))}
      </div>
    </div>
  );
}

function OpenRouterKey() {
  return (
    <div class="flex flex-col gap-2 shrink-0">
      <div class="flex flex-row items-center justify-between">
        <div class="text-sm font-semibold text-ink">OpenRouter</div>
        {chat.hasKey ? <Quiet label="Remove key" onPress={() => void saveKey("")} /> : <Quiet label="Get a free key" onPress={() => void open(KEYS_PAGE)} />}
      </div>
      {chat.hasKey ? (
        <div class="text-xs text-ink/60">Your key is saved in this Mac's keychain. Pick a free model below the question box.</div>
      ) : (
        <div class="flex flex-col gap-2">
          <div class="flex flex-col rounded-[12px] bg-elevated border border-ink/10">
            <TextInput class="px-3 py-[10px]" multiline placeholder="Paste your key, then press Return" onSubmit={(key: string) => void saveKey(key)} />
          </div>
          <div class="text-xs text-ink/60">Optional. It adds free models from other companies. Some of them may keep what you send, so don't use them for private pages.</div>
        </div>
      )}
    </div>
  );
}

function More(props: { about: string; onAbout: (text: string) => void }) {
  return (
    <div class="flex flex-col flex-1 min-h-0 gap-5 px-4 py-3 overflow-y-scroll">
      <div class="flex flex-col gap-2 shrink-0">
        <div class="text-sm font-semibold text-ink">About you</div>
        <div class="flex flex-col rounded-[12px] bg-elevated border border-ink/10">
          <TextInput class="px-3 py-[10px]" multiline placeholder="For example: product manager, Hyderabad" value={props.about} onChange={props.onAbout} />
        </div>
        <div class="text-xs text-ink/60">Alfred keeps this in mind, so you can ask things like “Does this job suit me?” It is saved as you type, stays on this Mac, and is sent with your questions.</div>
      </div>
      <div class="flex flex-row items-center gap-3 px-3 py-[10px] rounded-[12px] bg-elevated border border-ink/10 cursor-pointer shrink-0 hover:bg-ink/5" onClick={() => showLinks(true)}>
        <Icon name="bookmark" size={16} color="ink" />
        <div class="flex flex-col flex-1 min-w-0">
          <div class="text-sm font-medium text-ink">Forgotten Links</div>
          <div class="text-xs text-ink/60">Bring back links you never opened</div>
        </div>
      </div>
      <OpenRouterKey />
      <div class="flex flex-col gap-2 shrink-0">
        <div class="text-sm font-semibold text-ink">What Alfred can see</div>
        <div class="text-xs text-ink/60">Only the pages shown above the question box, and only when you send a question. Alfred can't click, type or change anything. Your question and those pages go to the service you pick: Claude Code and Codex use your own plans, and OpenRouter uses its free models.</div>
      </div>
    </div>
  );
}

function Chip(props: { tab: Tab }) {
  const tab = props.tab;
  const drop = () => {
    if (chat.added.includes(tab.id)) chat.added = chat.added.filter((id) => id !== tab.id);
    else chat.withCurrent = false;
    changed();
  };
  return (
    <div class="flex flex-row items-center gap-[6px] h-[26px] pl-2 pr-1 rounded-lg bg-ink/5 min-w-0 max-w-[190px]">
      <Favicon url={tab.url} favicon={tab.favicon ?? undefined} title={tab.title} size={13} />
      <div class="text-xs text-ink truncate min-w-0">{nameOf(tab)}</div>
      <div class="flex items-center justify-center size-[18px] rounded-md cursor-pointer shrink-0 hover:bg-ink/10" onClick={drop}>
        <Icon name="xmark" size={8} color="ink" />
      </div>
    </div>
  );
}

function ModelRow(props: { model: Model; onPick: (model: Model) => void }) {
  const model = props.model;
  return (
    <div class="flex flex-row items-center gap-2 h-[32px] px-2 rounded-[9px] cursor-pointer shrink-0 hover:bg-ink/5" onClick={() => props.onPick(model)}>
      <div class="text-sm font-medium text-ink truncate min-w-0 max-w-[180px]">{model.name}</div>
      <div class="flex-1 text-xs text-ink/60 truncate min-w-0">{model.about}</div>
      {chat.model.id === model.id ? <Icon name="checkmark" size={11} color="ink" /> : null}
    </div>
  );
}

function ServiceModels(props: { name: string; models: readonly Model[]; note?: string; onNote?: () => void; onPick: (model: Model) => void }) {
  return (
    <div class="flex flex-col shrink-0">
      <div class="px-2 pt-2 pb-1 text-[11px] font-medium text-ink/50">{props.name}</div>
      {props.models.map((model) => (
        <ModelRow key={model.id} model={model} onPick={props.onPick} />
      ))}
      {props.models.length === 0 && props.note ? (
        <div class={`flex items-center min-h-[30px] px-2 rounded-[9px] text-xs text-ink/60 ${props.onNote ? "cursor-pointer hover:bg-ink/5" : ""}`} onClick={() => props.onNote?.()}>
          {props.note}
        </div>
      ) : null}
    </div>
  );
}

function Models(props: { onPick: (model: Model) => void; onKey: () => void }) {
  return (
    <div class="flex flex-col pb-1 max-h-[300px] overflow-y-scroll shrink-0">
      <ServiceModels name={SERVICE_NAMES.claude} models={MODELS} onPick={props.onPick} />
      <ServiceModels name={SERVICE_NAMES.codex} models={chat.codex} note={chat.codexNote} onPick={props.onPick} />
      <ServiceModels name={SERVICE_NAMES.openrouter} models={chat.openRouter} note="Add a free key to use this" onNote={props.onKey} onPick={props.onPick} />
    </div>
  );
}

function Send(props: { ready: boolean; onSend: () => void }) {
  if (chat.busy) {
    return (
      <div class="flex items-center justify-center size-[30px] rounded-full bg-ink cursor-pointer shrink-0" onClick={() => stop()}>
        <Icon name="stop.fill" size={11} color="elevated" />
      </div>
    );
  }
  return (
    <div class={`flex items-center justify-center size-[30px] rounded-full shrink-0 ${props.ready ? "bg-ink cursor-pointer" : "bg-ink/25"}`} onClick={() => props.onSend()}>
      <Icon name="arrow.up" size={14} color="elevated" />
    </div>
  );
}

export default function Alfred(_props: {}, cx: ViewContext<{}>) {
  const [view, setView] = cx.useState<View>("chat");
  const [draft, setDraft] = cx.useState<string>(() => chat.draft);
  const [about, setAbout] = cx.useState<string>(() => chat.aboutMe);
  const [choosing, setChoosing] = cx.useState<boolean>(false);
  const [focus, setFocus] = cx.useState<number>(0);
  const watching = cx.useRef<boolean>(false);
  if (!watching.current) {
    watching.current = true;
    watch(() => cx.notify());
    activeChanged.on(() => cx.notify());
    updated.on(() => cx.notify());
  }
  const pages = pagesChosen();
  const typeAgain = () => setFocus((times: number) => times + 1);
  const write = (text: string) => {
    chat.draft = text;
    setDraft(text);
  };
  const send = (text: string) => {
    if (!text.trim() || chat.busy) return;
    write("");
    setChoosing(false);
    setView("chat");
    typeAgain();
    void ask(text);
  };
  const ideas = pages.length > 1 ? SEVERAL : pages.length === 1 ? [...ONE_PAGE, ...(chat.aboutMe ? [SUITS_ME] : [])] : [];

  return (
    <div class="flex flex-col size-full text-ink">
      <Header pages={pages} view={view} setView={setView} />
      {view === "more" ? (
        <More
          about={about}
          onAbout={(text: string) => {
            setAbout(text);
            saveAboutMe(text);
          }}
        />
      ) : view === "pages" ? (
        <Pages
          onDone={() => {
            setView("chat");
            typeAgain();
          }}
        />
      ) : chat.messages.length > 0 ? (
        <Talk />
      ) : (
        <Welcome ideas={ideas} onPick={send} />
      )}
      {view === "more" ? null : (
        <div class="flex flex-col mx-2 mb-2 p-[10px] rounded-[15px] bg-elevated border border-ink/10 shadow-xs shrink-0">
          <div class="flex flex-row flex-wrap items-center gap-1">
            {pages.map((tab) => (
              <Chip key={tab.id} tab={tab} />
            ))}
            {chat.withCurrent ? null : (
              <Quiet
                label="+ This page"
                onPress={() => {
                  chat.withCurrent = true;
                  changed();
                }}
              />
            )}
            {view === "pages" ? null : <Quiet label="+ Add a tab" onPress={() => setView("pages")} />}
          </div>
          <div class="flex flex-col">
            <TextInput
              class="px-1 py-3"
              multiline
              autoFocus
              focus={focus}
              placeholder={pages.length > 1 ? "Ask about these pages" : pages.length === 1 ? "Ask about this page" : "Ask anything"}
              value={draft}
              onChange={write}
              onSubmit={send}
              onCancel={() => (view === "chat" ? close() : setView("chat"))}
            />
          </div>
          {choosing ? (
            <Models
              onPick={(model) => {
                pickModel(model);
                setChoosing(false);
                typeAgain();
              }}
              onKey={() => {
                setChoosing(false);
                setView("more");
              }}
            />
          ) : null}
          <div class="flex flex-row items-center justify-between">
            <div class="flex flex-row items-center gap-[5px] h-[26px] px-2 rounded-lg cursor-pointer hover:bg-ink/5" onClick={() => {
                if (!choosing) findModels();
                setChoosing(!choosing);
              }}
            >
              <div class="text-xs text-ink/60">{chat.model.name}</div>
              <Icon name={choosing ? "chevron.up" : "chevron.down"} size={8} color="ink" />
            </div>
            <Send ready={draft.trim().length > 0} onSend={() => send(draft)} />
          </div>
        </div>
      )}
    </div>
  );
}
