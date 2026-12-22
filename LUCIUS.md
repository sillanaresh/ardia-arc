# Lucius

Lucius is a personal Mac browser that looks and works like Arc. It is built from [Ardia](https://github.com/ardia-browser/ardia), an open source browser that runs on Chromium, the same engine as Chrome.

This page explains what is different from Ardia, how updates work, and how to go back to an older version. If you are an AI agent about to change or update Lucius, read [`.agents/guides/lucius.md`](.agents/guides/lucius.md) and [`.agents/guides/lucius-history.md`](.agents/guides/lucius-history.md) as well.

To start with a new agent, open this repository and say: "Read LUCIUS.md and the two Lucius guides, then …" followed by what you want.

## How updates work

Lucius does not update itself. Ardia has its own updater, but it is switched off in Lucius. If it were on, it would replace Lucius with plain Ardia and remove every change listed below.

There are two kinds of update, and both arrive the same way:

| What changes | Where it comes from |
| --- | --- |
| Security fixes, new Chromium versions and new Ardia features | Ardia publishes them. An agent merges them into this repository. |
| Arc look, extra features and fixes made for Lucius | An agent writes them in this repository. |

To update, open this repository in a coding agent and say "update Lucius". The agent merges, builds and tests. The new version then waits until you close Lucius, and goes in by itself. Open Lucius again and you are on the new one. If you restart your Mac before closing Lucius, ask the agent to install again.

Lucius tells you when there is something to bring in. Once a day it checks two things: which Chromium version Ardia uses, and whether Ardia has released a new version. When there is a newer one of either, the Update button appears at the bottom of the sidebar. Press it to read what to do. It doesn't install anything by itself. After you press it, it stays away for three days for a security update and a week for a new Ardia version.

Lucius can only follow Ardia. When Chrome has a fix that Ardia hasn't taken yet, the button doesn't appear, because there is nothing to bring in.

Never install Ardia from its website on the same Mac. Ardia and Lucius share the same data folder, so running both can damage your tabs and settings.

## What is different from Ardia

### The Arc look

- The sidebar matches Arc's sizes, fonts, icons, colours and spacing. These were measured from screen recordings of Arc.
- The space name sits above the pinned tabs. Click it to fold or unfold them.
- Folders, tab rows, the Clear line and the New Tab row look and behave like Arc's.
- The address field is in the sidebar. Copy Link, Site Controls and Clear appear when the pointer is over the sidebar.
- When the sidebar stays open, the page has a small frame and a soft shadow around it. When it is hidden, the page fills the window.
- The plus button at the bottom of the sidebar opens a card with New Space, New Folder, New Split and New Tab.
- Tab names leave out the site's own name, so "Bat - Wikipedia" shows as "Bat".
- The command bar (⌘T) floats over the page, and ⌘L opens over the address field. Both list the tabs you already have open, not sites from your history.
- When the sidebar is hidden, move the pointer to the left edge to see it.
- Copying an address shows Arc's "Copied Current URL" message.
- In a split, each page has its own small bar with Back, Forward, the site name and Close. The page in use also has Reload, Copy Link, Site Controls and the split menu, and a border in the space's strong colour. Add Split (Control Shift =) opens the command bar in the middle of the window: pick an open tab or type an address to fill the new pane. Share Split View is left out, because Arc made those links on its own servers.
- The right-click menus of tabs, split pairs, folders and the space follow Arc's order and wording and have no icons. Archive Tab closes a tab, and you find it again with the box at the bottom left of the sidebar. Everything that Arc doesn't have is under **More** in the same menu.

### Extra features

You don't need to remember any shortcut. Move the pointer to the right edge of the window and leave it there for a moment. A half wheel rolls out, called the **Utility Belt**, with the tools below that make sense for the page you are on.

- Point at a tool to see its name beside it, then click the tool or its name. You only have to point in its direction. The dark one is the one a click will use.
- Scroll to turn the wheel. It has more tools than you see at once, and it never ends.
- Alfred, the bow tie, always stays in the middle and is chosen when the wheel opens, so a click right at the edge opens Alfred.
- A faded tool can't be used on this page, and its name tag says why. Snooze, Watch and Auto Reload open a small menu with the times.
- Move the pointer away to close it.

| Feature | Where to find it |
| --- | --- |
| Snooze Tab: close a tab and have it come back later | Right-click a tab › More |
| Auto Reload: reload a tab every few minutes | Right-click a tab › More |
| Watch for Changes: get a notification when a page or a price changes | Right-click a tab › More |
| Highlights: mark text that stays marked when you return | Select the text and press Highlight in the bubble above it. To remove one, click the yellow text and press Remove Highlight. Highlight Text in the Utility Belt and ⌃⌘H do both as well |
| Search your highlights | Type `hl` and a space in the command bar |
| Copy Highlights | Command bar |
| Copy Page as Markdown: copy a clean version of a page for notes or an AI chat | Command bar |
| QR code for the page | Right-click a tab › More, or the command bar |
| Open every link in selected text | Select text, then right-click |
| Only the tab in front plays sound | Settings › Tabs |
| Mute Other Tabs | Right-click a tab › More, while another tab plays sound |
| Go to Tab Playing Sound | Command bar |
| Close every tab from one site, or tabs not viewed in a week | Right-click a tab › More › Close Tabs |
| Sort tabs by when you last viewed them | Right-click empty space in the sidebar › More › Sort Tabs |
| Copy the links of all open tabs | Right-click empty space in the sidebar › More, or the command bar |
| Duplicate a tab in an incognito window | Right-click a tab and hold ⌥ |
| Ask Alfred: ask questions about the page you are on, or several tabs together | Utility Belt, ⌥⌘A, or the command bar |
| Forgotten links: links that you saved and haven't opened for three days | The Utility Belt or the command bar lists all of them |

### Alfred and Forgotten links

Both come in one plugin. It is off until you turn it on in Settings › Plugins, under Alfred.

**Alfred** opens a panel on the right. To close it, press × at its top right, press Esc while typing, press ⌥⌘A, or click the bow tie in the Utility Belt again. The chat is still there when you open it again.

It answers the same way Wingbeat does. Press the model's name under the question box to choose who answers and how much effort it puts in. Low is quickest, Max thinks longest and uses the most of your plan, and Medium is used unless you change it:

| Who answers | What it needs | What it costs |
|---|---|---|
| Claude: Haiku (fastest, used unless you change it), Sonnet, Opus (smartest) | Claude Code on this Mac, signed in | Nothing extra. It counts towards your Claude plan |
| Codex: the newest Luna (fastest), Sol and Astra (smartest). The ones your ChatGPT plan doesn't have are faded | Codex on this Mac, signed in | Nothing extra. It counts towards your ChatGPT plan |
| OpenRouter: free models only | A free key, pasted in Settings under ⋯ and kept in the Mac's keychain | Nothing. Some free models may keep what you send, so don't use them for private pages |

Codex shows its answer all at once. The others write it word by word.

Answers can hold headings, nested lists, tick boxes, tables, coloured code with a copy button, quotes, coloured tips and warnings, formulas and links. A link opens in a new tab. Pictures are shown as a link and are never loaded by themselves.

- It can only read. It can't click, search the web, open pages or change files.
- Pages are sent to the service you chose only when you ask a question, and only the pages shown above the question box. Remove one with ×, or add more with "+ Add a tab".
- The text of the page you are on is sent as you see it, including when you are signed in. Think about that on bank or email pages.
- It can't see incognito windows.
- Return sends a question and Shift-Return starts a new line.
- The ⋯ button opens Alfred's settings: which services can answer, the OpenRouter key, and a short note about you, so you can ask things like "Does this job suit me?"
- Chats are not saved. They go away when you press New chat or quit.

**Forgotten links** looks in every folder in the sidebar of the space you are in, whatever its name. Click it in the Utility Belt to see every link in them that you haven't opened for three days, oldest first, in Alfred's panel. Each row names the folder it is in. There is no upper limit, so a link from six months ago is still there. It leaves the list when you open it or take it out of the folder. If there are none, the panel says why.

### Name, icon and windows

- Your space's colour is Purple with the blend measured from Arc. You can try other colours in Settings › Profiles and come back to Purple: the blend is kept. Only Reset there removes it.
- The app is called Lucius and has the Armor bat icon. The bat is an original drawing.
- If you quit in full screen, Lucius opens in full screen. A window you have never resized opens as large as the screen.

## Names that still say Ardia

Some names have to stay the same, because changing them would sign you out of websites or lose your data:

- the data folder, `~/Library/Application Support/com.ardia.browser`
- the settings folder, `~/.config/ardia`
- the "Ardia Safe Storage" item in your keychain, which protects your saved passwords and cookies
- the `ardia` command

## Going back to an older version

Each install first moves the app you had into `~/ardia-backup.noindex`, in a folder named after the date and time. The installer prints the exact command to go back. It looks like this, with the folder name filled in:

```sh
rm -rf "/Applications/Lucius.app" && mv ~/ardia-backup.noindex/<date-time>/Lucius.app /Applications/Lucius.app
```

Quit Lucius before you run it. The backup holds the app and your settings folder. It does not hold your tabs, history or passwords, which stay in the data folder.

Each backup takes a lot of disk space. You can delete old ones once the new version works well for you.

## What is still waiting

- **Passkeys with Touch ID.** Apple has to approve a special permission for Lucius. Until then, websites ask for a phone and Bluetooth instead.
