# Lucius: the personal Arc-style build

This repository is a fork of Ardia. It builds **Lucius**, one person's daily browser on macOS (Apple Silicon). `LUCIUS.md` explains it to the owner. This guide is for the agent doing the work.

`.agents/guides/lucius-history.md` holds what the code can't tell you: decisions that were reversed, the rules read from Arc, traps, and a checklist for adding things. Read it before you change the look, a Lucius feature or the scripts. These guides win over compaction summaries, private memory and old commit messages.

The rest of `AGENTS.md` was written for the Ardia project. Where it talks about issues, pull requests, reviewers, the Land gate, releases or CI, skip it: none of that runs here. Its rules on focus, user data, comments and attribution still apply.

## The goal, in order

1. The browser stays safe and working. It holds real logins, tabs and passwords.
2. It looks and feels like Arc. Arc shuts down on 22 December 2026 and can't be measured after that. The sizes in the code are the record. Don't round them, tidy them or swap them for Ardia's design tokens.
3. It has the latest Chromium security fixes.
4. It gains small, useful features.

## Where things stand (21 December 2026)

- Installed: everything on `mine/main`. The base is Ardia `0.2.52-nightly.7` with Chromium 159.0.8154.112.
- The Arc look is finished and accepted, including the sidebar's colour. Don't reopen it unless the owner asks.
- Nothing is half built. What is open is under "Waiting or planned" at the end.
- Update this section when any of it changes.

## Working with the owner

- Messages are often dictated. "RDA", "RDI" or "huddy" means Ardia, "Lucia" means Lucius, "utility bell" means the Utility Belt. Work out the meaning; ask only if it changes what you do.
- "Install" means build if needed, then run `install.sh`. "Update Lucius" means the steps under "Bringing in Ardia's latest code". "Just tell me your thoughts" means change nothing.
- They want an honest opinion, including disagreement, and one clear rule instead of many small choices. When they are unsure, recommend and explain in a line or two.
- When something looks wrong to them, trust that first and measure. They have usually been right.
- They care about tokens, battery and time as much as the result. Keep the battery well above empty.

- Make the routine choices yourself. Explain results in short, plain sentences, without jargon.
- Run only the tests a change needs, and run them once. Don't leave background jobs running.
- Say plainly what you checked and what you couldn't. Don't report something as fixed if you only reasoned about it.
- The owner's Lucius is usually open. Never quit it, replace it, drive it or write to its data folder. `install.sh` waits for it to close. The one exception so far: when the owner asked for their space's colour back, it was set with `profiles.setLook` on the control socket of the open app.
- Don't mention the "Ardia Safe Storage" keychain prompt. It doesn't come back after normal rebuilds.

## Repository rules

- `mine` is the owner's public repository, `sillanaresh/ardia-arc`. Push with `git push mine HEAD:main`.
- `origin` is Ardia. Fetch from it. Never push to it or open anything on it.
- Commit with the owner's GitHub noreply address, the one on existing commits. Never use their personal address.
- The repository is public. Keep recordings, screenshots of real pages, tokens and personal details out of it.
- Don't rename the repository until Apple answers the passkey request, which links to it.

## Build, try, install

```sh
scripts/personal/build.sh            # release build, then names, brands and signs it
scripts/personal/try.sh start https://example.com
scripts/personal/try.sh shot target/try.png
scripts/personal/try.sh stop
scripts/personal/install.sh          # installs now, or by itself when Lucius is next closed
git push mine HEAD:main
```

- `build.sh` stops at 30% battery (`LUCIUS_BATTERY_FLOOR` changes it). It writes `target/personal-build.log` and leaves the app at `target/personal.noindex/Ardia.app`.
- `personalize-build.sh` sets the name, removes Ardia's update feed, rewrites Chromium's own text and logos through `brand-engine.py`, and signs with the owner's Apple Development certificate. Keep the same certificate and bundle id, or the Mac asks for keychain access again.
- `install.sh` never replaces a running app. While Lucius is open it prepares the new version, leaves a small process waiting for Lucius to close, and swaps the apps with a rename. The owner asked for this, so run it after a good build without asking them to quit first. The result is in `target/personal-install.log`. A restart of the Mac ends the wait, so run it again.
- `install.sh` moves the old app and `~/.config/ardia` to `~/ardia-backup.noindex/<stamp>`, then rewrites the `arc` theme and a few settings. A change to the theme belongs in this script, or the next install undoes it.
- Keep every extra copy of the app inside a `.noindex` folder, so Spotlight shows only one.

### Traps when trying a build

- `try.sh` sets `ARDIA_FRAME_TAP`. Without it, a hidden window that is fully covered stops drawing, and captures show an empty command bar or old popovers. That looks like a bug and isn't one.
- A hidden copy can't show full screen, menus, alerts or anything that needs focus. Only the owner can confirm those, so ask them to look.
- The Arc look comes from the theme file, not from code defaults. A copy without `arc.json` shows Ardia's look.
- `scripts/personal/arc-shot.sh <label>` draws the Arc sidebar, command bar and menus without a running app, into `.context/shots`. `scripts/personal/arc-shot.sh <label> utility-belt` draws the Utility Belt in light and dark, and works while the screen is locked. Its sizes match a real Arc screenshot to the pixel, so measure there before changing a size.
- After any change to a colour, panel, button or card, run `node --test --test-name-pattern="own backdrop|hard-coded white" scripts/gpui-invariants.test.mjs` and `cargo test -p ardia-ui --lib -- plain_panels`. They fail when something picks up the space's colour or a hand-picked white. Two other checks in that file, for file length and for spacing and opacity numbers, already fail on Lucius's sizes measured from Arc and Wingbeat.
- For any other picture without a running app, draw the window with `gpui::HeadlessAppContext`. `crates/ardia-app/tests/password_popover.rs` is a working example.

## Bringing in Ardia's latest code

1. Tag the installed source: `git tag lucius-before-update`. Branch from it.
2. `git fetch origin main`. Read what changed in the sidebar, command bar, windows and engine.
3. Revert the rename first. It is the newest commit titled "Call the … build Lucius …", and it touches hundreds of files that would otherwise conflict.
4. Merge `origin/main`. Expect real conflicts in `crates/ardia-ui/src/sidebar`, `crates/ardia-ui/src/omnibox`, `crates/ardia-ui/src/window`, the settings list and the tab menus. Take Ardia's structure, then put Lucius's sizes and behaviour back into it.
5. Bring the name back. Cherry-pick the reverted commit without committing, then run `python3 scripts/personal/rename.py`, which also renames Ardia's new text. Read its diff. New file paths may need a line in `BARE`, and new technical names may need a rule in `KEEP`.
6. If the engine changed, `engine/engine-key.sh --platform macos` prints a new key. When `packages/ardiacore/prebuilt-engines.tsv` has no row for it, find the matching `engine-<first 12 characters>` release on Ardia's GitHub and add a row. Check that the checksum matches both GitHub's digest and the published `.sha256` file. Never build Chromium for this.
7. Run the tests for the crates you merged. Many new Ardia tests expect Ardia's own sizes or timing. Change those numbers only after you have confirmed that the Lucius behaviour is the intended one.
8. Draw the Arc sidebar with `scripts/personal/arc-shot.sh <label>` and compare `arc-pinned-active` and the three `arc-split` drawings with the ones from before the merge. Tests don't notice a lost Arc detail: the Chromium 159 update quietly gave the New Tab row a fill that Arc doesn't have, and the owner found it.
9. Build, try the Arc layout, install, push, and tell the owner the Chromium version and anything that now behaves differently.

Look at changed defaults as well: `git diff lucius-before-update HEAD -- crates/ardia-state/src/settings.rs`. Tell the owner about any they would notice.

## Where things are

| Part | Files |
| --- | --- |
| Arc look switches (`spaceName`, `arcFolders`, `arcCommandBar`, `arcFieldButtons`, `arcRows`, `arcToolbar`, `arcToast`, `utilityBelt`, `dragCapture`, `plainPanels`, `arcSplit`, `arcMenus`) | `crates/ardia-theme/src/theme_look.rs`, switched on by `scripts/personal/install.sh` |
| Sidebar, space name row, footer | `crates/ardia-ui/src/sidebar`, `sidebar/space_row.rs` |
| Command bar and address dropdown | `crates/ardia-ui/src/omnibox/view.rs`, `omnibox/view/arc.rs` |
| One plain colour for every panel, menu, card, button and page (`plainPanels`) | `WindowTreatment::for_panels` in `crates/ardia-theme/src/window_treatment.rs`, read by `Look::panels` and `Palette::theme_panel` in `crates/ardia-ui/src/look.rs`. Guarded by `crates/ardia-ui/src/tests/plain_panels.rs` and a check in `scripts/gpui-invariants.test.mjs` |
| Split view and the frame around the page: a bar on each pane, the blue border, grey chips, the page's soft shadow (`arcSplit`) | `crates/ardia-ui/src/content/toolbar/arc_pane.rs`. It works by giving the layout a 32 point toolbar row and a frame of 10 while a split is open, whatever the page frame setting says, so the page starts under the bar. `framed` in the same file decides when the frame shows: with a split, or with the sidebar docked. One page with the sidebar hidden fills the window. Add Split opens the centred command bar over the window and leaves the empty pane pale, as Arc does (`centre_bar_over` in `content/split_empty.rs`). The bar always takes the page's colour, also with website colours off. The border colour is `arc_strong_tint` in `sidebar/group_list/folder_icon.rs` and the chips are `arc_chip_tones` in `sidebar/drag.rs`. Panels and bubbles that belong to a page are placed by `pane_under_bar` in `site/render.rs`, so they stay in the pane in use |
| Right-click menus in Arc's order (`arcMenus`) | `crates/ardia-ui/src/popovers/arc_menu.rs`. The lists `TAB`, `TABS`, `FOLDER`, `SPACE`, `PAIR` and `SPLIT_BUTTON` hold item keys in order, and `TITLES` holds Arc's wording. An item that isn't in a list lands under More by itself, so a new Ardia item is never lost. `pair_menu` builds the menu of a split pair from the split menu, the several-tabs menu and each tab's own menu |
| The card above the plus button (`arcMenus`) | `crates/ardia-ui/src/popovers/context_menu/new_card.rs`, for `MenuTarget::Create`. It is drawn, never a macOS menu. The empty sidebar keeps `MenuTarget::NewTab`, which is the space's menu |
| Address buttons and Clear show only while the pointer is over the sidebar | `sidebar_pointed` in `crates/ardia-ui/src/sidebar/clear_divider.rs` |
| Short messages at the top right | `crates/ardia-ui/src/popovers/arc_toast.rs` |
| Screenshots start with a plain crosshair | `crates/ardia-ui/src/window/capture`, on with `dragCapture`. Space switches to Ardia's way of picking a part of the page |
| Highlight and Remove Highlight in the selection bubble | `crates/ardia-ui/src/site/selection.rs`. `highlight.js` selects a whole highlight when it is clicked, so the bubble opens for it. A new `SiteAnswer` must also be listed in `prompt_msg` in `site/mod.rs`, or its click does nothing |
| Snooze Tab | `crates/ardia-state/src/snooze.rs`, `crates/ardia-app/src/snooze_waker.rs`. Snooze, Auto Reload and Watch share one thread in `timekeeper.rs`. It sleeps until something is due or a setting changes, and has no timer at all when none of them is in use |
| Auto Reload | `crates/ardia-state/src/auto_reload.rs`, `crates/ardia-app/src/auto_reloader.rs` |
| Watch for Changes | `crates/ardia-state/src/page_watch.rs`, `crates/ardia-app/src/page_watcher.rs` |
| Highlights, Copy Page as Markdown | `crates/ardia-app/src/highlights.rs`, `crates/ardia-app/src/page_markdown.rs`, `crates/ardia-app/assets/reader` |
| QR code | `crates/ardia-ui/src/qr_code.rs`, `crates/ardia-ui/src/site/qr_panel.rs` |
| Opening in full screen, screen-sized windows | `crates/ardia-ui/src/window/full_screen_restore.rs`, `crates/ardia-app/src/window_frames/macos/placement.rs` |
| Update reminder | `crates/ardia-app/src/updater/reminder.rs` |
| Alfred, Forgotten links | `extras/plugins/alfred`, copied to `~/.config/ardia/plugins` by `install.sh`. Pages are read through the `tabs.markdown` control method in `page_markdown.rs` |
| How answers are drawn | `crates/ardia-ui/src/plugins/markdown.rs` reads Markdown, `markdown/code.rs` colours code and `markdown/math.rs` reads LaTeX. `shell_widgets/answer.rs` draws it. The rules come from Wingbeat's `MessageBlock.swift`, `MessageInline.swift`, `CodeHighlighter.swift` and `MessageContentView.swift`; formulas are new, because Wingbeat shows them as plain text |
| Utility Belt, the wheel at the right edge | `crates/ardia-ui/src/window/utility_belt.rs`. Add a tool as one entry in `TOOLS` in `utility_belt/tools.rs`. The first entry is beside Alfred when the wheel opens, and the last one sits just above it. Alfred is `ASK_ALFRED` and never turns with the ring |
| Name and icon | `scripts/personal/rename.py`, `scripts/personal/brand-engine.py`, `assets/brand/lucius` (`build.py` redraws every size), `crates/ardia-theme/src/winter_icon.rs` |

## Names that must stay Ardia

Changing any of these loses data or signs the owner out:

- the bundle id and data folder `com.ardia.browser`, and the settings folder `~/.config/ardia`
- the keychain items "Ardia Safe Storage", "Ardia Connected Accounts" and "Ardia Plugins"
- the folders "Ardia Sync", "Ardia Shared", "Ardia Share Staging" and "Ardia Translate", and profile folders that start with "Ardia "
- the `ardia` command and process name
- the App ID `io.github.sillanaresh.ardia`, which is waiting for Apple
- text about the Ardia project's own catalog, report server and usage counts

## Decisions already made

| Decision | Why |
| --- | --- |
| Stay on Ardia instead of moving to another Arc-style browser | It has the closest base and frequent Chromium updates, and the Arc work is already in it |
| Arc parts are switches in the theme file | Ardia's own look keeps working, so merges and tests stay manageable |
| The floating sidebar is 84% the space's colour and 16% the blurred page behind it, in light themes with no transparency | Measured from Arc. The docked sidebar is solid in both |
| Picking a colour in Settings keeps the blend made for each colour. Only Reset removes it | Ardia's swatches in Settings threw the blend away, so the owner lost the Arc blend by trying Grey and going back to Purple. The menu on a space already kept it |
| The sidebar's colour and sizes stay as they are | The owner compared it with Arc on 21 December, accepted it at about 95% and said the last small difference at the top right is fine |
| The owner's Arc blend is Purple with `{"stops":[{"color":{"r":0.8741,"g":0.8721,"b":0.9871,"a":1},"x":0.35,"y":0.3},{"color":{"r":0.993,"g":0.9253,"b":0.9313,"a":1},"x":0.65,"y":0.7}],"intensity":1,"grain":0,"texture":"grain","translucency":0,"angle":132,"mode":"auto"}` | Measured from Arc, which can't be measured again after it closes. If it is ever lost, send it as `theme` with `"color":"purple"` to `profiles.setLook` on the control socket. Stock Purple is darker and has no pink |
| Ardia's updater is removed from the app | An update from Ardia would replace Lucius |
| `ArdiaLoginKeychain` is set in the app's `Info.plist` | Without it a personal build can't read saved passwords and signs the owner out everywhere |
| New lists in the command bar show open tabs, not history | Arc does this, and the owner noticed sites they had never opened |
| `appIconTintWithTheme` is off by default | The Dock keeps the Armor icon |
| The update reminder watches Ardia's Chromium version, not Chrome's, and Ardia's stable releases, not its nightlies | An update can only bring in what Ardia has. A reminder the owner can't act on is noise, and Ardia makes a nightly almost every day |
| Alfred is a plugin with no tools | The browser itself stays free of AI code, as `AGENTS.md` asks. A page can't make it do anything, because it can only write text |
| Alfred runs the installed `claude` or `codex`, or OpenRouter's free models, never a paid API | The owner asked for this. `src/claude.ts`, `src/codex.ts` and `src/openrouter.ts` are ports of Wingbeat's `ClaudeCode.swift`, `Codex.swift` and `AIChatService.swift`; when Wingbeat's options change, change them here too |
| Codex always gets its model list from `chatOnlyList` | Codex decides a model's tools from that list. Without the file it would offer tools for files and commands. `codexlist.ts` writes it again each time Lucius starts |
| Only the sidebar and the frame around the page show the space's colour. Everything else is white, or neutral grey in dark mode, and takes it from the shared `plainPanels` colours. Never fix one panel's colour by hand | The owner's space is pink and the owner uses the classic look, where Ardia fills panels with the window's colour. Fixing the wheel, the messages and Alfred's panel one by one left the selection bubble rosy. `try.sh` uses the classic look too, so a hidden copy shows what the owner sees |
| Alfred shows only the newest Luna, Sol and Astra (`FAMILIES` in `codex.ts`) | The owner doesn't want old models listed. `codex debug models` says what the plan has, and the `--bundled` list says what exists, so a missing one is shown faded |
| Forgotten Links show only in Alfred's panel, not in the sidebar | The owner saw no point in having them in two places, and Arc's sidebar has no such card |
| Every feature a person starts by hand goes in the Utility Belt | The owner doesn't remember shortcuts. A shortcut can exist as well, and the belt shows it under the name. Features that act on one tab in the sidebar stay in its menu too |
| Comparing tabs has no separate feature | The owner turned it down. Asking about several tabs covers it |
| Snoozed, watched and auto-reloading tabs never sync | They belong to this Mac only |

## Waiting or planned

- **Passkeys.** Apple must approve `com.apple.developer.web-browser.public-key-credential` for `io.github.sillanaresh.ardia`. The request was sent on 18 December 2026 and still showed Submitted on 22 December, under the App ID's Capability Requests tab. Apple sends no acknowledgement; its answer goes to the owner's iCloud address. Then the owner makes a macOS App Development profile with that App ID. Run `ARDIA_PROVISIONING_PROFILE=<file> scripts/personal/personalize-build.sh`, then install. `ArdiaActsAs` keeps the existing data folder. Afterwards the owner sets Lucius as the default browser again and allows the keychain prompt and the camera, microphone and notification prompts once more.
- **For the owner to confirm, when they mention it:** the crosshair pointer shows when a screenshot starts; the Auto Reload, Watch and Snooze menus open from the Utility Belt; Lucius no longer flashes at a small size when it opens. A hidden copy can't show these.
- **Not yet seen with real data:** a reminder for a new Ardia release, and the Forgotten Links list across several folders.
- **History from Arc.** Arc's goes back further than Lucius's. Only the owner can import it, in Lucius, with only History ticked.
- **Codex.** Sol and Astra need a paid ChatGPT plan. The free plan has Luna only and a small limit.
- **More for Alfred.** It only reads today. Letting it click, search or fill in forms needs the owner's agreement first, because a web page could then try to steer it.
