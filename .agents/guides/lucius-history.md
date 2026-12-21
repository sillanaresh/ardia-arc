# Lucius: what changed, what we know about Arc, and traps

Lucius was built between 16 and 21 December 2026 in one very long conversation that was compacted more than twenty times. Compaction loses details and keeps old plans alive. This file holds what an agent can't see in the code. Read `lucius.md` first. Read this file before you change the look, a Lucius feature or the build scripts.

If a compaction summary, a private memory note, an old commit message or your own recollection disagrees with these two guides, the guides win. When the owner decides something new, change the guides in the same commit.

## Answers that changed

The left column is what you may still find in old summaries and commits. Only the right column is true.

| Before | Now |
| --- | --- |
| Panels, menus and messages take the space's colour, or are made white one at a time | One shared plain colour (`plainPanels`). Only the sidebar and the frame around the page show the space's colour. The selected row in the command bar keeps it too, as in Arc |
| The "Copied Current URL" message is lavender | Every short message is white, or neutral grey in dark mode |
| Alfred's panel is filled with 55% or 82% of the space's colour | Plain. Solid ink only on a ready Send button |
| Picking Purple in Settings brings the Arc blend back | It did not until 21 December: the swatches deleted the blend. Now they keep it, and only Reset removes it |
| Forgotten Links is a card in the sidebar with three links a day | Alfred's panel only, reached from the Utility Belt or the command bar, with no limit |
| Forgotten Links looks in one folder named Random, Read Later or similar | Every folder in the current space, whatever its name |
| Highlights use a shortcut or a menu item | Select text and press Highlight in the bubble. Click yellow text for Remove Highlight. The shortcut still works |
| Highlights work since 18 December | They turned yellow but were never saved until 20 December (`5c8d4b6732`) |
| A screenshot starts with a part of the page chosen | It starts with nothing chosen and a crosshair, as ⌘⇧4 does. Space switches to choosing a part |
| The address field and ⌘L list often visited sites | They list open tabs, never history |
| Pointing at a tab shows a card or its full name | Nothing appears, as in Arc |
| Alfred lists every Codex model | Only the newest Luna, Sol and Astra. Ones the plan doesn't have are faded |
| Alfred uses Claude Code only | Claude Code, Codex on the owner's plan, or OpenRouter's free models |
| The owner quits Lucius, then an agent installs | `install.sh` waits and swaps by itself when Lucius closes |
| Check for Updates leads to Ardia's update | It explains that updates come through an agent. Lucius reminds the owner when there is something to bring in |
| The update reminder is only for security fixes | Also for new stable Ardia releases |
| Arc's sidebar looks lighter because the wallpaper shows through | Wrong. The floating sidebar shows a little of the web page behind it |
| Compare Tabs is planned | Turned down |
| The repository is private, and the app is called Ardia | Public since 18 December, for Apple's passkey review. The app is called Lucius |

## The look lives in three places

Most confusion about "it looked different before" came from this. A picture from the wrong place proves nothing.

1. **The code** in this repository, behind the switches in `theme_look.rs`.
2. **The theme file and settings** in `~/.config/ardia`, rewritten by every `install.sh`: the ten switches, the light mode colours, 36 pt rows with 5 pt gaps, a 228 pt sidebar, New Tab at the top, five open tabs in the command bar, no tab hover card and no tab menu button.
3. **The owner's saved settings**, which live only in the browser's own data on this Mac. Nothing in the repository restores them. If the profile is ever reset, set these again:
   - Interface style classic (not glass), appearance auto, spaces follow the appearance
   - Address bar in the sidebar, sidebar hides itself, page frame 0, new tab opens the command bar, command bar centred, new tabs at the top, selected tab glow full, links to other sites open in Peek, unused tabs cleaned up after 12 hours
   - `glassTintWithTheme`, `extendWebsiteColor` and `appIconTintWithTheme` off
   - The space's colour: Purple with the blend written in `lucius.md`

The owner uses light mode, full screen and the sidebar that slides out at the left edge. Check that combination first. `try.sh` copies the first two places and sets the classic style, the sidebar address bar and the command bar for new tabs. It has an empty profile, so it shows the stock colour of a new space, not the owner's blend.

## What we know about Arc

Arc closes on 22 December 2026. Sizes and colours measured from it are in the constants that start with `ARC_` and in `omnibox/view/arc.rs`, `popovers/arc_toast.rs`, `sidebar/space_row.rs` and `sidebar/group_list/folder_icon.rs`. These rules came from recordings and are easy to break by accident:

- The command bar and the address dropdown open and close in a single frame, with no animation.
- The New Tab row has no fill when nothing happens. It is drawn as selected while the command bar for a new tab is open.
- The arrow before Clear shows only while the current tab is a pinned one.
- Only the current pinned tab shows the unload dash. Other open pinned tabs show a cross.
- A title that is too long ends in an ellipsis. It doesn't fade.
- The sidebar that slides out is a floating panel. Both of its corners at the top are rounded, there is a small gap around it, and it closes quickly when the pointer leaves.
- The address field shows extensions, then Copy Link, then Site Controls.
- Icons in the toolbar and footer are Apple's SF Symbols at 16 pt. Compare against the real symbols. `arc-shot.sh` draws them; without it the shots use stand-in drawings with the wrong size and weight.
- The folder is drawn in the space's hue at full strength, with a bold name.

Not copied, on purpose or because we never found the rule:

- the grey backing that Arc sometimes puts behind a hovered row's close button
- the second line under a pinned tab, such as "2 Recent"
- dark mode, split view, Little Arc, the archive and the right-click menus. The owner was asked for a recording of these and none came, so they still look like Ardia's

**The sidebar is finished.** On 21 December the owner compared both side by side, called them about 95% the same, felt that the top right of the Lucius sidebar may be slightly darker, and said to leave it. Don't adjust it unless they ask.

The Arc recordings are in `.context/arc-compare` and `.context/tmp/rec2` of the `nashville` workspace on this Mac. They show private pages, so git ignores them and they must never be pushed. Archiving that workspace deletes them.

## Traps that cost us time

**Colours and pictures**
- A test copy that differs from the owner's settings looks fine while theirs is wrong. That is how the rosy bubble was missed.
- Measure before you explain a colour. Two guesses given to the owner were wrong: the wallpaper, and that picking Purple was safe.
- `screencapture` fails while the screen is locked or when the window is on another full-screen Space. `arc-shot.sh` works with the screen locked. The recorder in `ARDIA_FRAME_TAP` leaves out pages, icons and see-through layers, and the main window stops drawing while the screen is locked.
- Speed measured with the screen locked is meaningless, because little is drawn.
- `Palette::card` was see-through in the owner's space before `plainPanels`. For a panel use `theme_panel`.

**Build and test**
- `build.sh | tee` hides a failed build. Read the exit code before you try the app, or you will test the old one. Don't edit `crates` while it builds.
- Tests: `CARGO_TARGET_DIR=$PWD/target/arc-test nice cargo test -j 8 -p <crate> --lib -- <filter>`. That folder grows past 90 GB. Delete it when space is short; the next run is only slower.
- To see whether Lucius is open use `pgrep -f "^/Applications/Lucius.app/Contents/MacOS/"`. `pgrep -x` misses it.
- Quote globs such as `'*.rs'` in zsh. Screenshot names from macOS hold a special space before AM or PM, so match them with a glob.
- The scripts are checked too: no comments, and every `sleep` needs a loop with an end.

**Driving a hidden copy**
- `try.sh ask '{"method":"input",...}'` clicks and types in the browser's own controls only. For the page itself use DevTools on port 9333, `Input.dispatchMouseEvent` and `Runtime.evaluate`.
- Open a page with `PUT http://127.0.0.1:9333/json/new?<address>`. The control socket has no `tabs.create`, `tabs.open`, `tabs.activate` or `tabs.select`; a test that used one ran on the wrong page.
- `try.sh` copies the installed theme file. A new switch must be added to `~/lucius-try/config/themes/arc.json` by hand until it is installed.
- Plugins are off in a new copy. To turn Alfred on, copy `extras/plugins/alfred` to `~/lucius-try/config/plugins`, write its entry in `~/lucius-try/PluginsV3/grants.json` with `"enabled": true` and the permissions it needs, and start the copy again.

## When you add something

| Adding | Also change, or a test fails or nothing happens |
| --- | --- |
| A look switch | `OPT_IN_PARTS` and the message in its test, `spec/config.md`, `install.sh`, the table in `lucius.md` |
| A Utility Belt tool | One entry in `TOOLS`, and the feature list in `LUCIUS.md` |
| Text in the interface | A line in `crates/ardia-ui/src/i18n/zh_hans.json` |
| A setting | The count in `settings.rs` and `settings_choices.rs`, both `session-v11.json` and `session-v12.json` fixtures, `setting_schemas.json`, `config_settings.rs`, the Chinese text |
| A command | Its spec at the same position as in the enum |
| A control socket method | The catalogue digest in the ardia-app test that then fails |
| A button in the bubble over a page | `prompt_msg` in `crates/ardia-ui/src/site/mod.rs`, or its click is swallowed |
| Something that runs on a timer | A job in `timekeeper.rs`. No threads or polling of its own |
| A panel, card or menu | Nothing for colour: use the shared primitives and `Palette` |

## Ideas

**Turned down by the owner:** a Compare Tabs table, Forgotten Links in the sidebar, old model versions in Alfred, features that need a remembered shortcut.

**Suggested and not answered:** time and energy used per site, focus hours, finding the same product in other shops.

**On phones:** Arc Search on iPhone keeps working for now as a smaller browser without sync, and has no end date. On Android it stops on 22 December. The owner doesn't want Edge, Chrome, Firefox or Brave. We suggested keeping Arc Search and later building a personal iPhone app from `apps/iphone`, which needs iOS 26. The owner hasn't decided, and hasn't said which iPhone they have.
