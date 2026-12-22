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

The owner uses light mode, full screen and the sidebar that slides out at the left edge. Check that combination first. `try.sh` copies the first two places and sets the classic style, the sidebar address bar, the command bar for new tabs, page frame 0 and website colours off. It has an empty profile, so it shows the stock colour of a new space, not the owner's blend.

## What we know about Arc

Arc closes on 22 December 2026. Sizes and colours measured from it are in the constants that start with `ARC_` and in `omnibox/view/arc.rs`, `popovers/arc_toast.rs`, `sidebar/space_row.rs` and `sidebar/group_list/folder_icon.rs`. These rules came from recordings and are easy to break by accident:

- The command bar and the address dropdown open and close in a single frame, with no animation.
- The New Tab row has no fill when nothing happens. It is drawn as selected while the command bar for a new tab is open.
- The arrow before Clear shows only while the current tab is a pinned one.
- Clear and the buttons in the address field show only while the pointer is over the sidebar. Without it the line runs to the full width and the field shows only the site name. In a split the field shows Copy Link and Share.
- A page beside the docked sidebar has a frame of 10, rounded corners and a soft shadow. One page with the sidebar hidden fills the window. We saw the docked frame in a window, and assume the same in full screen.
- A tab's row drops the site's own name: "Bat" for "Bat - Wikipedia". A longer title that only mentions the site stays whole, and so does a name the owner typed.
- Only the current pinned tab shows the unload dash. Other open pinned tabs show a cross.
- A title that is too long ends in an ellipsis. It doesn't fade.
- The sidebar that slides out is a floating panel. Both of its corners at the top are rounded, there is a small gap around it, and it closes quickly when the pointer leaves.
- The address field shows extensions, then Copy Link, then Site Controls.
- Icons in the toolbar and footer are Apple's SF Symbols at 16 pt. Compare against the real symbols. `arc-shot.sh` draws them; without it the shots use stand-in drawings with the wrong size and weight.
- The folder is drawn in the space's hue at full strength, with a bold name.

Not copied, on purpose or because we never found the rule:

- the grey backing that Arc sometimes puts behind a hovered row's close button
- the second line under a pinned tab, such as "2 Recent"
- Share Split View, in the split menu and the split pair's menu. Arc made a link to the split on its own servers, and Lucius has no server to host one
- dark mode, Little Arc and the library. They still look like Ardia's. Arc's versions are written down in the next section, ready to copy if the owner asks

**The sidebar is finished.** On 21 December the owner compared both side by side, called them about 95% the same, felt that the top right of the Lucius sidebar may be slightly darker, and said to leave it. Don't adjust it unless they ask.

The Arc recordings and pictures are in `.context/arc-compare` and `.context/tmp/rec2` of the `nashville` workspace on this Mac. They show private pages, so git ignores them and they must never be pushed. Archiving that workspace deletes them.

## Arc's other views, measured on 21 December 2026

Recorded from Arc 1.178.2 the day before it closed, in a 1280 by 776 window with Arc's default space colour. The pictures are in `.context/arc-compare/final/arc-last`, with the element positions in the `tree-*.txt` files beside them. Sizes are in points and colours are sRGB. Split view and the right-click menus were copied the same day (`arcSplit`, `arcMenus`). The rest was not.

**Window.** View > Appearance (Automatic, Light, Dark) changes the whole window, not only pages. Outside full screen the desktop shows through the sidebar while Arc is in front, and the sidebar turns plain when another window is in front.

**Split view**

- A split always has a frame of 10 around it and a gap of 10, with rounded corners, also in full screen with the sidebar hidden, where a single page fills the screen. The border lies on the page's own edge, not in the gap. A handle 2 wide and 24 tall sits in the middle of the gap, black at 20%, and 50% under the pointer. Around every page is a black shadow of 28% with a blur of 3 and no offset.
- The active pane has a border 2 wide in the space's strong colour, `#1f2aff` in light mode and `#2f39ff` in dark. The other pane has none.
- Each pane has its own bar, 32 tall with a hairline under it, which takes the colour at the top of the page. When the sidebar is hidden, the first pane has the sidebar button before Back. The active one shows Back, Forward, Reload, Copy Link with the site name in the middle, Site Controls, the split menu and Close. The other shows Back, Forward, the site name and Close. The site name itself is centred and the link hangs to its left. On a light page the name is black at 60%, the icons 55% and a resting arrow 25%. On a dark page they are white at 75%, 67% and 25%.
- Back, Forward and Reload leave the top of the sidebar while a split is open.
- In the sidebar the pair is one selected row, 36 tall, holding two grey chips 26 tall with an icon and a title each. Pointing at the row shows a cross on each chip. When the pair isn't selected the chips lose their fill.
- Add Split View is Control Shift =. It opens a pale pane that says "Search or Enter URL…" with the command bar over the window, and closing a pane is Control Shift -. The bar lists your other open tabs, leaving out those already in the split, and the New Tab row is drawn as selected. In Arc's picture the bar sits about 80 points right of the window's centre and 45 higher; one picture wasn't enough to find the rule, so Lucius centres it as the owner asked. Lucius does the same otherwise (`centre_bar_over` in `content/split_empty.rs`, which opens the new tab bar aimed into the empty pane): picking an open tab moves it into the pane, typing an address opens it there, Escape closes the bar and a second Escape removes the empty pane. Clicking the pale pane opens the bar again.
- Split menu: Move Left, Move Right | Add Right Split, Add Left Split | Separate Tab from Split, Convert to Vertical Split View | Share Split View.

**Little Arc**

- Option Command N opens only a command bar, 490 by 329, near the top right of the screen. Its suggestions are sites, not open tabs, and it has a cross on the right.
- Once a page loads, the window grows to nearly the whole screen. It has no sidebar and one bar 47 tall in the space's colour: window buttons, an address field 31 tall with the site name in the middle, extensions, Copy Link, and a white button "Open in Space 1 ⌘O" with the space's name in its colour.
- A closed Little Arc page goes to the archive.

**Library**

- The button at the bottom left replaces the sidebar with a rail 112 wide and a list 305 wide. The page slides to the right and keeps its size.
- The rail holds Media, Downloads, Easels, Spaces, Boosts and Archived Tabs, each an icon in the space's strong colour above a bold name. The current one has a grey fill. A back arrow is at the bottom left.
- Downloads and Archived Tabs have a search field and a Filter button, then rows with an icon, a title and a grey second line, grouped by day (Today, Yesterday, 3 days ago).
- Spaces shows each space as a tall card with its tabs, a theme brush, a move handle and a menu, and a round plus button beside it.

**Right-click menus.** They are ordinary macOS menus without icons.

| On | Items, with a bar where Arc draws a line |
| --- | --- |
| A tab | Copy Link, Share \| Change Icon, Rename, Mute, Customize Page \| Open in Split View, Duplicate, Move to \| Archive Tab, Archive Tabs Below |
| A pinned tab | The same, with Edit Pinned Page after Customize Page, and Remove Pin in place of the two archive items |
| A split pair | Share Split View \| Separate All Tabs, Add Tab, Convert to Vertical Split View \| Tab Options, with a submenu for each tab \| Change Icon, Rename \| Duplicate, Move to \| Archive Item, Archive Tabs Below |
| A folder | Share Folder \| New Nested Folder, Turn into Space, Copy All Links \| Change Icon, Rename \| Duplicate, Move to \| Delete |
| The space name, or empty space in the sidebar | Change Space Icon, Rename Space, Edit Theme Color, Set Profile \| New Folder, Live Folders \| Share Space \| Manage Spaces \| Delete Space |
| The plus button (a normal click) | New Space, New Folder \| New Easel, New Boost \| New Split, New Tab. This one has icons and shortcuts, and New Tab at the bottom starts selected |

**Dark mode colours.** The window is see-through, so these include a little of a dark blue desktop.

| Part | Colour |
| --- | --- |
| Sidebar, top to bottom | `#0d1333` to `#140e27` |
| Address field | `#252c48` |
| Selected row | `#4b5068` |
| Command bar | `#1a1a1a` to `#383835`, neutral, with the page blurred behind it |
| Selected row in the command bar | `#454cdc` |
| Little Arc command bar | `#18181c` |
| Plus menu, and its selected row | `#050627` and `#2e3391` |
| Sidebar that slides out, top to bottom | `#28283e` to `#300f23`, with the page and desktop blurred behind it and a thin light edge |

## Traps that cost us time

**Colours and pictures**
- Changing what a menu target means changes every button that opens it. Giving the empty sidebar the space's menu also gave it to the plus button, and that shipped. Search for the target before changing it.
- "Everything is done" was said before every Arc picture had been compared with the same scene in Lucius. The owner found the split view, and a full comparison then found about ten more. Compare every picture, also with the pointer over things, before saying so.
- A test copy that differs from the owner's settings looks fine while theirs is wrong. That is how the rosy bubble was missed, and how the split view first shipped without its frame and page colours. When the owner changes a setting that affects the look, add it to `try.sh`.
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
- `cx.on_next_frame` never runs in a test window, so anything it opens is missing there. Use `cx.defer_in` when the work only has to wait for the current update to finish.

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
