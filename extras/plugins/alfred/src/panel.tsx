import type { ViewContext } from "ardia/ui";
import { Favicon, FollowScroll, Icon, IconButton, Markdown, TextInput } from "ardia/widgets";
import { activate, activeChanged, open, updated } from "ardia/tabs";
import { writeText } from "ardia/clipboard";
import {
  SERVICES,
  ask,
  askAgain,
  changed,
  chat,
  findModels,
  pagesChosen,
  pagesToAdd,
  pickEffort,
  pickModel,
  saveAboutMe,
  saveKey,
  servicesOn,
  startAgain,
  stop,
  switchService,
  watch,
} from "./chat";
import { MODELS } from "./claude";
import { close, show, shown, watchView, whenClosed } from "./dock";
import { everyForgotten } from "./links";
import { KEYS_PAGE } from "./openrouter";
import { since } from "./pick";
import { SERVICE_NAMES, effortFor } from "./service";
import type { Message, Tab } from "./chat";
import type { View } from "./dock";
import type { Effort, Model, Service } from "./service";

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
const EFFORT_NAMES: { [effort in Effort]: string } = { low: "Low", medium: "Medium", high: "High", max: "Max" };
const CARD = "flex flex-col rounded-[13px] bg-elevated border border-ink/10 shrink-0";

const drawn = new Set<() => void>();
let listening: (() => void)[] = [];
let drawnPages = "";

const keyOf = (pages: Tab[]): string => JSON.stringify(pages.map((tab) => [tab.id, tab.title, tab.url, tab.favicon]));

function redraw(): void {
  for (const draw of drawn) draw();
}

function redrawIfPagesChanged(): void {
  if (shown.view !== "chat" || keyOf(pagesChosen()) !== drawnPages) redraw();
}

function listen(draw: () => void): void {
  drawn.add(draw);
  if (listening.length === 0) listening = [activeChanged.on(redraw), updated.on(redrawIfPagesChanged)];
}

watch(redraw);
watchView(redraw);
whenClosed(() => {
  drawn.clear();
  for (const stopListening of listening) stopListening();
  listening = [];
});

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

function titles(view: View, pages: Tab[]): [string, string] {
  if (view === "links") return ["Forgotten Links", "Not opened for 3 days or more"];
  if (view === "settings") return ["Settings", "How Alfred answers"];
  return ["Alfred", reading(pages)];
}

function Header(props: { pages: Tab[]; view: View }) {
  const chatting = props.view === "chat";
  const [title, about] = titles(props.view, props.pages);
  return (
    <div class="flex flex-row items-center gap-[10px] pl-3 pr-2 pt-3 pb-2 shrink-0">
      <div class="flex items-center justify-center size-[34px] rounded-full bg-ink/7 shrink-0">
        <Icon name={props.view === "links" ? "bookmark" : "ardia.alfred"} size={props.view === "links" ? 16 : 23} color="ink" />
      </div>
      <div class="flex flex-col flex-1 min-w-0">
        <div class="text-[15px] leading-tight font-semibold text-ink">{title}</div>
        <div class="text-xs text-ink/60 truncate">{about}</div>
      </div>
      <div class="flex flex-row items-center shrink-0">
        {chatting && chat.messages.length > 0 ? <IconButton name="square.and.pencil" label="New chat" onPress={startAgain} /> : null}
        {chatting ? (
          <IconButton
            name="ellipsis"
            label="Settings"
            onPress={() => {
              findModels();
              show("settings");
            }}
          />
        ) : (
          <IconButton name="chevron.left" label="Back to the chat" onPress={() => show("chat")} />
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
        <div class="max-w-[86%] px-[13px] py-2 rounded-[15px] bg-ink/7 text-[14px] leading-[21px] text-ink">{message.text}</div>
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

function Forgotten() {
  const { folder, tabs } = everyForgotten();
  const now = new Date();
  if (tabs.length === 0) {
    return (
      <div class="flex flex-col flex-1 min-h-0 gap-1 px-4 py-3">
        <div class="text-sm font-semibold text-ink">{folder ? `Nothing forgotten in ${folder}` : "No folder for saved links yet"}</div>
        <div class="text-sm text-ink/60">
          {folder
            ? "You opened every link there in the last 3 days. The ones you leave longer will show up here."
            : "Make a sidebar folder named Read Later, Saved or Random and put links in it. The ones you don't open for 3 days show up here."}
        </div>
      </div>
    );
  }
  return (
    <div class="flex flex-col flex-1 min-h-0 px-2 pb-2 overflow-y-scroll">
      <div class="px-2 pt-1 pb-2 text-xs text-ink/60 shrink-0">{`${tabs.length} in your ${folder} folder, oldest first`}</div>
      {tabs.map((tab) => (
        <div key={tab.id} class="flex flex-row items-center gap-[10px] h-[46px] px-2 rounded-[11px] cursor-pointer shrink-0 hover:bg-ink/5" onClick={() => void activate(tab.id)}>
          <Favicon url={tab.url} favicon={tab.favicon ?? undefined} title={tab.title} size={16} />
          <div class="flex flex-col flex-1 min-w-0">
            <div class="text-sm text-ink truncate">{tab.title || tab.url}</div>
            <div class="text-xs text-ink/60 truncate">{`Last opened ${since(tab.lastActiveAt, now)}`}</div>
          </div>
        </div>
      ))}
    </div>
  );
}

function aboutService(service: Service): string {
  if (service === "claude") return "Uses your Claude plan";
  if (service === "codex") return chat.codex.length > 0 ? "Uses your ChatGPT plan" : chat.codexNote || "Uses your ChatGPT plan";
  return chat.hasKey ? "Free models, with your key" : "Free models, needs a free key";
}

function Switch(props: { on: boolean }) {
  return (
    <div class={`flex flex-row items-center w-[34px] h-[20px] p-[2px] rounded-full shrink-0 ${props.on ? "justify-end bg-ink/70" : "justify-start bg-ink/20"}`}>
      <div class="size-[16px] rounded-full bg-elevated shadow-xs" />
    </div>
  );
}

function Services() {
  return (
    <div class="flex flex-col gap-2 shrink-0">
      <div class="text-sm font-semibold text-ink">Who can answer</div>
      <div class={CARD}>
        {SERVICES.map((service) => (
          <div key={service} class="flex flex-row items-center gap-3 px-3 py-[9px] cursor-pointer" onClick={() => switchService(service)}>
            <div class="flex flex-col flex-1 min-w-0">
              <div class="text-sm font-medium text-ink">{SERVICE_NAMES[service]}</div>
              <div class="text-xs text-ink/60 truncate">{aboutService(service)}</div>
            </div>
            <Switch on={!chat.off.includes(service)} />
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
        <div class="text-sm font-semibold text-ink">OpenRouter key</div>
        {chat.hasKey ? <Quiet label="Remove key" onPress={() => void saveKey("")} /> : <Quiet label="Get a free key" onPress={() => void open(KEYS_PAGE)} />}
      </div>
      {chat.hasKey ? (
        <div class="text-xs text-ink/60">Your key is saved in this Mac's keychain.</div>
      ) : (
        <div class="flex flex-col gap-2">
          <div class={CARD}>
            <TextInput class="px-3 py-[10px]" multiline placeholder="Paste your key, then press Return" onSubmit={(key: string) => void saveKey(key)} />
          </div>
          <div class="text-xs text-ink/60">Optional. Some free models may keep what you send, so don't use them for private pages.</div>
        </div>
      )}
    </div>
  );
}

function Settings(props: { about: string; onAbout: (text: string) => void }) {
  return (
    <div class="flex flex-col flex-1 min-h-0 gap-5 px-4 py-3 overflow-y-scroll">
      <Services />
      {chat.off.includes("openrouter") ? null : <OpenRouterKey />}
      <div class="flex flex-col gap-2 shrink-0">
        <div class="text-sm font-semibold text-ink">About you</div>
        <div class={CARD}>
          <TextInput class="px-3 py-[10px]" multiline placeholder="For example: product manager, Hyderabad" value={props.about} onChange={props.onAbout} />
        </div>
        <div class="text-xs text-ink/60">Alfred keeps this in mind, so you can ask things like “Does this job suit me?” It stays on this Mac and is sent with your questions.</div>
      </div>
      <div class="flex flex-col gap-1 shrink-0">
        <div class="text-sm font-semibold text-ink">What Alfred can see</div>
        <div class="text-xs text-ink/60">Only the pages shown above the question box, and only when you ask. They go to the service you pick. Alfred can't click, type or change anything.</div>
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

function Choice(props: { label: string; on: boolean; onPress: () => void }) {
  return (
    <div
      class={`flex flex-1 items-center justify-center h-[26px] rounded-lg text-xs cursor-pointer ${props.on ? "bg-elevated text-ink font-medium shadow-xs" : "text-ink/60 hover:text-ink"}`}
      onClick={() => props.onPress()}
    >
      {props.label}
    </div>
  );
}

function ModelRow(props: { model: Model }) {
  const model = props.model;
  if (model.locked) {
    return (
      <div class="flex flex-row items-center gap-2 h-[36px] px-2 shrink-0">
        <div class="flex-1 text-sm text-ink/40 truncate min-w-0">{model.name}</div>
        <div class="px-[7px] py-[2px] rounded-md bg-ink/5 text-[11px] text-ink/60 shrink-0">Needs ChatGPT Plus</div>
      </div>
    );
  }
  return (
    <div class="flex flex-row items-center gap-2 h-[36px] px-2 rounded-[9px] cursor-pointer shrink-0 hover:bg-ink/5" onClick={() => pickModel(model)}>
      <div class="text-sm font-medium text-ink truncate min-w-0 max-w-[180px]">{model.name}</div>
      <div class="flex-1 text-xs text-ink/60 truncate min-w-0">{model.about}</div>
      {chat.model.id === model.id ? <Icon name="checkmark" size={12} color="ink" /> : null}
    </div>
  );
}

function modelsOf(service: Service): readonly Model[] {
  if (service === "claude") return MODELS;
  return service === "codex" ? chat.codex : chat.openRouter;
}

function Picker(props: { service: Service; onService: (service: Service) => void; onKey: () => void }) {
  const services = servicesOn();
  const models = modelsOf(props.service);
  const needsKey = props.service === "openrouter" && !chat.hasKey;
  return (
    <div class="absolute bottom-full left-0 right-0 mb-[6px] occlude flex flex-col gap-2 p-2 rounded-[15px] bg-elevated border border-ink/10 shadow-lg">
      <div class="absolute inset-0 rounded-[14px] bg-elevated" />
      {services.length > 1 ? (
        <div class="flex flex-row p-[3px] rounded-[10px] bg-ink/7 shrink-0">
          {services.map((service) => (
            <Choice key={service} label={SERVICE_NAMES[service]} on={service === props.service} onPress={() => props.onService(service)} />
          ))}
        </div>
      ) : null}
      <div class="flex flex-col max-h-[216px] overflow-y-scroll shrink-0">
        {models.map((model) => (
          <ModelRow key={model.id} model={model} />
        ))}
        {models.length > 0 ? null : needsKey ? (
          <div class="flex items-center h-[36px] px-2 rounded-[9px] text-sm text-ink cursor-pointer hover:bg-ink/5" onClick={() => props.onKey()}>
            Add a free key to use these models
          </div>
        ) : (
          <div class="px-2 py-2 text-xs text-ink/60">{chat.codexNote}</div>
        )}
      </div>
      {chat.model.service === props.service && chat.model.efforts.length > 0 ? (
        <div class="flex flex-row items-center gap-3 pl-2 pt-2 border-t border-ink/10 shrink-0">
          <div class="text-xs text-ink/60 shrink-0">Effort</div>
          <div class="flex flex-row flex-1 p-[3px] rounded-[10px] bg-ink/7">
            {chat.model.efforts.map((effort) => (
              <Choice key={effort} label={EFFORT_NAMES[effort]} on={effortFor(chat.model, chat.effort) === effort} onPress={() => pickEffort(effort)} />
            ))}
          </div>
        </div>
      ) : null}
    </div>
  );
}

function modelLabel(): string {
  const effort = effortFor(chat.model, chat.effort);
  return effort ? `${chat.model.name} · ${EFFORT_NAMES[effort]}` : chat.model.name;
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
    <div class={`flex items-center justify-center size-[30px] rounded-full shrink-0 ${props.ready ? "bg-ink cursor-pointer" : "bg-ink/7"}`} onClick={() => props.onSend()}>
      <Icon name="arrow.up" size={14} color={props.ready ? "elevated" : "ink"} />
    </div>
  );
}

export default function Alfred(_props: {}, cx: ViewContext<{}>) {
  const view = shown.view;
  const [draft, setDraft] = cx.useState<string>(() => chat.draft);
  const [about, setAbout] = cx.useState<string>(() => chat.aboutMe);
  const [choosing, setChoosing] = cx.useState<Service | null>(null);
  const [focus, setFocus] = cx.useState<number>(0);
  const watching = cx.useRef<boolean>(false);
  if (!watching.current) {
    watching.current = true;
    listen(() => cx.notify());
  }
  const pages = pagesChosen();
  drawnPages = keyOf(pages);
  const typeAgain = () => setFocus((times: number) => times + 1);
  const write = (text: string) => {
    chat.draft = text;
    setDraft(text);
  };
  const send = (text: string) => {
    if (!text.trim() || chat.busy) return;
    write("");
    setChoosing(null);
    show("chat");
    typeAgain();
    void ask(text);
  };
  const ideas = pages.length > 1 ? SEVERAL : pages.length === 1 ? [...ONE_PAGE, ...(chat.aboutMe ? [SUITS_ME] : [])] : [];

  return (
    <div class="relative flex flex-col size-full text-ink">
      <Header pages={pages} view={view} />
      {view === "links" ? (
        <Forgotten />
      ) : view === "settings" ? (
        <Settings
          about={about}
          onAbout={(text: string) => {
            setAbout(text);
            saveAboutMe(text);
          }}
        />
      ) : view === "pages" ? (
        <Pages
          onDone={() => {
            show("chat");
            typeAgain();
          }}
        />
      ) : chat.messages.length > 0 ? (
        <Talk />
      ) : (
        <Welcome ideas={ideas} onPick={send} />
      )}
      {choosing ? <div class="absolute inset-0 occlude" onClick={() => setChoosing(null)} /> : null}
      {view === "links" || view === "settings" ? null : (
        <div class="relative flex flex-col mx-2 mb-2 p-[10px] rounded-[15px] bg-elevated border border-ink/10 shadow-xs shrink-0">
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
            {view === "pages" ? null : <Quiet label="+ Add a tab" onPress={() => show("pages")} />}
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
              onCancel={() => (choosing ? setChoosing(null) : view === "chat" ? close() : show("chat"))}
            />
          </div>
          {choosing ? (
            <Picker
              service={choosing}
              onService={setChoosing}
              onKey={() => {
                setChoosing(null);
                show("settings");
              }}
            />
          ) : null}
          <div class="flex flex-row items-center justify-between">
            <div class="flex flex-row items-center gap-[5px] h-[26px] px-2 rounded-lg cursor-pointer hover:bg-ink/5" onClick={() => {
                if (!choosing) findModels();
                setChoosing(choosing ? null : chat.model.service);
              }}
            >
              <div class="text-xs text-ink/60">{modelLabel()}</div>
              <Icon name={choosing ? "chevron.up" : "chevron.down"} size={8} color="ink" />
            </div>
            <Send ready={draft.trim().length > 0} onSend={() => send(draft)} />
          </div>
        </div>
      )}
    </div>
  );
}
