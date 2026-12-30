# Architecture

```
main.rs    command line
app.rs     the window, tabs, commands (one thread, one App)
engine.rs  the only file that talks to WebView2
a11y.rs    names, keyboard and UI Automation for what app.rs draws
paint.rs   layout, hit testing, themes, GDI drawing
motion.rs  what glides, and which places have to be drawn again
tone.rs    the desktop's colour, and every colour that comes from it
folders.rs opens folders in RustExplorer, or in Explorer without it
offers.rs  what the search engine offers to complete the words in the bar
rules.rs   pure decisions: address or search, shortcuts, when a tab rests
store.rs   settings, bookmarks, history, session on disk; reads other browsers' bookmarks
vault.rs   the saved passwords, closed for this Windows account
browsers.rs  reads the passwords of other browsers, when asked
shield.rs  the ad blocker: lists, what is refused, what each page is given (assets/*.js)
defaults.rs  Hasty among the browsers of Windows, in the user's part of the registry
pages.rs   hasty:// pages
```

| Asked for | Where it is |
|---|---|
| Browser core, tabs, navigation, sessions | `app.rs` |
| Engine adapter, network, cache, permissions, downloads | `engine.rs`, done by the engine itself |
| History, bookmarks, settings | `store.rs` |
| Privacy | `shield.rs` + the engine's tracking prevention + private windows |
| Diagnostics | `hasty://memoria/` |
| Extensions | not built; see Limits in the README |

## Why WebView2

Compared on 26 December 2026, and again for speed on the 30th: nothing faster was found that runs on Windows. In one Speedometer 3 run on a Mac, Servo had 28 points and Chrome 66.

| Engine | What you ship | Windows sandbox | Security updates | Verdict |
|---|---|---|---|---|
| **WebView2** | nothing, it is part of Windows 11 | yes, Chromium's | Microsoft, automatic | chosen |
| CEF | about 140 MB compressed | yes | yours to rebuild and ship, every two weeks | same engine, far more work and disk |
| Servo 0.9 | 115 MB exe | **no**: its source starts content "Unsandboxed" on Windows | monthly, breaking | not safe for everyday browsing yet |
| Ultralight 2 | proprietary | not verified | not verified | no WebGL statement found; not for the open web |
| Ladybird, Gecko | no Windows embedding | – | – | not usable |

Sources: [WebView2 process model](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/process-model), [CEF builds](https://cef-builds.spotifycdn.com/index.json), [CEF branches](https://chromiumembedded.github.io/cef/branches_and_building), [Servo 0.9](https://servo.org/blog/2026/12/11/servo-0.9.0-release/), [Servo's sandbox code](https://github.com/servo/servo/blob/v0.9.0/components/constellation/sandboxing.rs), [Speedometer 3 run](https://github.com/jonathanKingston/browser-engine-experiments/issues/805).

`app::run` starts the engine before the window shows: it takes a quarter of a second, and does it while the window is drawn. When there is no engine it offers to run Microsoft's own installer, downloaded then and there from `go.microsoft.com`. While Hasty is open Windows may bring a newer engine: the running one stays as it is, so a line asks to close and open Hasty again.

The engine is started as WebView2 comes, with no option of Chromium's. The one exception is the fast mode, chosen in the settings: `engine::KEPT` turns on the engine's Back/Forward cache, and a page gone back to is there in some 15 ms, as it was left. It holds two pages for two minutes, some 85 MB; six pages took over 400. Its names are the engine's own and may go away with an update: pages would then load again. All the windows open share one engine, which takes only one set of options: a window that asks for the other finds it refused, and follows (`App::follows`).

The cost of the choice: it is Chromium underneath, and its memory is the engine's, not ours to shrink. What the browser can do is start fewer engine processes and rest the ones nobody looks at. Servo is worth another look when it has a sandbox on Windows: only `engine.rs` would change.

## Links and pages

`assets/press.js` is in every page and works only at a press. It asks the engine (speculation rules) for the page of a link as the button goes down: the page comes sooner by as long as the press lasts. It leaves alone links that act (sign out, delete), files, new tabs and, after the first, the sites that change their pages by themselves. The engine does it only over https and, for another site, only when that site has no cookies here. The blocker's scripts are still there first: `tests/shield.mjs` looks.

It also takes away what an address carries only to follow who opens it, as `rules::clean` does for the bar: one list, `rules::TRACKERS`, for both. An address that is signed stays whole.

`App::visit` asks before opening from the bar or the start page an address another tab has; links in pages never ask. A page answered with 404 or 410 has a line with a button for the Internet Archive (`rules::archived`): nothing is sent before it is pressed, and nothing is offered for addresses of this computer or its network. `assets/speed.js` and `assets/unlock.js` run only when asked for, in the frames of other sites too: a tab keeps its frames for that (`Tab::frames`).

## Memory

1. The window draws the start page itself. Behind it the tab's page area is made at once and kept aside (`Tab::spare`), because starting the engine takes longer than a search does; the first address entered takes it. It costs an empty window about 140 MB.
2. A restored session loads only the open tab.
3. A hidden tab stops drawing and is told to use less memory, at once.
4. After a while it is suspended: it stops working, but keeps most of its memory.
5. Later it is unloaded, which is what gives memory back, keeping its address and title. Never with sound, or with something it would lose: see below.

How long depends on the mode and on the wait in the settings (5 minutes unless changed):

| Mode | Suspended after | Unloaded after | When memory is short |
| --- | --- | --- | --- |
| Balanced | the wait | three times the wait, 15 minutes at least | unloaded after the wait |
| Saver | half of it | the wait | unloaded after 1 minute |
| Fast | three times the wait | never | only when it is about to end, after the wait |

Short is less than 20% of the computer's memory free, until 25% is; about to end is less than 10%, until 15% is (`rules::room`): without the gap the memory one tab gives back would be enough to stop, and the next page to start again. While it is short one tab goes every ten seconds, the longest unseen first. When it is about to end all those that can go do, and a tab is suspended after 1 minute in every mode.

`Tab::state` says where a tab is: active, in the background, suspended, discarded (unloaded, or restored and not opened yet) or restoring. It is worked out from what the tab holds, not kept beside it.

What a tab is doing is asked of three places, because the engine suspends a page that is recording or in a call without a word:

- `engine::WATCH` runs in every frame, other sites' included. It says once that the user wrote something (real events only: many pages fill and tick their own fields), and every 20 seconds that a microphone, a camera, a shared screen, a call or a video in its own window is in use. A tab that has said so in the last 90 seconds is neither suspended nor unloaded. A page can send these words too; all it gains is that its own tab stays.
- `engine::sleep` looks at the page just before suspending it. A site allowed to notify stays awake. A PDF, a page that would warn before being left, or one with a filled field where the user has written is suspended but never unloaded.
- The engine tells of sound. The wait starts again when it stops, so that a pause between two songs is not idleness.

A download goes on after its tab is unloaded: the browser process owns it.

`engine::sleep` also keeps the scroll position and the journey (`rules::Trail`). When the tab is loaded again the page is taken back there as it grows, unless the user moves first, and Back and Forward go through `Trail` where the engine has nothing. Such a step uses `location.replace`, so the engine's own journey never holds the same page twice.

`rules::rest` holds 4 and 5 and is tested. `--minute=2` makes a minute last two seconds and `--free=15` makes it believe that 15% of the memory is free, so that `tests/use.mjs` can watch it happen; no page and no link can carry an option.

## The ad blocker

`shield.rs` reads eight lists (EasyList, EasyPrivacy, EasyList Italy and five of uBlock Origin's) with Brave's `adblock` crate. A thread downloads them once a day, compiles them and keeps the result in `filtri/blocco.dat`, which the next start loads while the engine is starting. If one list does not come, the old set stays. Until the first set is there, `HOSTS` refuses the largest networks.

1. **Requests.** `engine::guard` asks to hear of every script, picture, film and data request, not of style sheets and fonts. The engine waits for the answer, so `App::verdict` only looks: no disk, no network. A refused file that a site would break without is replaced by one of `assets/stubs.js`. Frames are refused as they start, windows as they are asked for.
2. **Before a page begins**, `App::on_dress` gives the engine a script for that host: the scriptlets its rules ask for (`assets/scriptlets.js`) and what to hide (`assets/hide.js`). It is worked out once for each address and taken away with the page. Asked for as the page starts, the script is there before the page's own. The page must not be held until the engine says so: the engine says it only once the page goes on, and neither would move.
3. **While it grows**, `hide.js` says each new class and id once (`hasty:nomi`) and gets back the rules for every site that concern them: all of them would be tens of thousands. The answer is stopped before the page's own listeners.

A page gets its script when its address is known (`App::on_dress`). A site that answers at once can come before it, one new site in eight on a local server, and tabs loaded from a saved session never had it: so the scripts are given again as each page and frame begins (`App::scripts`) and stop by themselves where they already are.

A list never brings code: it chooses among the scriptlets written here and gives them words. Those that change what a site answers obey only uBlock Origin's lists. Its rules that put code of their own in a page (`trusted-rpnt`) are ignored for this reason.

Three things keep it light. Two lines out of three only refuse a whole host: `Hosts` keeps each as a number of 8 bytes, and the library is asked only what spares it or takes its place. A page gets only the scriptlets its rules name (`wanted`). And the script of a site is the same letter by letter each time: were it not, every frame would have it taken away and given again, 9 ms each. On a page of 400 pictures the blocker costs no more than runs differ among themselves (318 ms with it, 312 without), and some 6 MB in the window's process. The library's table of public suffixes, 700 KB, is replaced by `assets/suffixes.bin` (`node assets/suffixes.mjs` writes it anew).

YouTube is the lists' work but for one thing. Its server keeps a film back for most of the length of the ads it had planned, so a page without them stands still for some 6 seconds. `hasty-youtube` sees the player stand still and asks once more for the same film, as one without ads (`isInlinePlaybackNoAd`): it starts after 2. Now and then the server waits all the same, so it is asked twice at most. Emptying the first answer, or calling the player another (`clientScreen`), broke the film when tried on 29 December 2026.

Why not an extension: the engine ignores them in private windows and gives them no buttons. Off, the blocker loads, downloads and hears nothing.

## The browser's own pages

`pages.rs` writes them whole each time they open: one style sheet, one script, no state in the page. A page asks with `postMessage`; `App::on_message` does it and, for a setting, answers with the words to show once it is on disk. What is taken out of a list goes at once and can be put back once: the window keeps the last one and its place.

The welcome (`hasty://benvenuto/`) is a page and not part of the start page, which the window draws. It takes the first tab of a profile that has no bookmarks and no history, until it is dismissed.

The help page lists every shortcut with the command it runs. A test presses each one through `rules::shortcut`, and fails when a shortcut or a menu line is missing from the page.

## Passwords

`vault.rs` keeps them in one file, `password.dat`, closed whole with DPAPI for this Windows account. It is read when a page asks for a login or the list is opened, and dropped at once. A file that does not open is never written over.

`engine::LOGIN` runs in web pages and only says things: a login is empty, a login was sent, its field has gone. The answer goes back as a script that first checks the page's origin (`engine::fill`), never as a message, which the page could listen to. A login fits a page with the same host and port, `www.` aside, and one saved over https is never given to http. The offer to save waits until the password field has gone, so a refused password is not offered.

The list holds no password; one reaches the page only when its line is opened.

`browsers.rs` reads the others, after a click on their name. Chromium's files open with the DPAPI key kept beside them; entries marked `v20` are closed for that browser alone and are left there, with the way to export them. Firefox's are opened by its own `nss3.dll`, from `logins.db` or `logins.json`, whichever its preferences say is in use. SQLite is the one inside Windows. None of these libraries is loaded before the click.

## Suggestions

The list under the bar is Windows' own (`IAutoComplete`); `rules::suggest` and `rules::blend` choose what is in it. Bookmarks, pages and past searches come from this computer at once. 150 ms after the last letter, `offers.rs` asks the chosen engine over WinHTTP, without cookies, and its answer joins the list if the words are still the same. Windows would sort the list by name, so each line carries an unseen sign for its place (`PLACE`). `rules::ask` decides what may be sent: never a whole address, a path, or anything with `@`.

`rules::finish` completes the name of a known site in the bar itself, selected, only at a letter written by hand (`App::write`): never after a paste, Backspace or Delete. Past searches are offered in the list but never completed. After a completion Ctrl+Z brings back what the bar held before the writing (`App::unwrite`). What was written is kept apart (`App::written`): the engine is never asked about the part that was added.

The thread and its connection exist only while the bar is in use, and `winhttp.dll` is loaded at the first question, so a window at rest and the start cost what they did.

## Closing

The engine closes a page without its `beforeunload`. Its own way of asking (`Page.close`) runs the page's farewell as soon as it is allowed to, so a window with many tabs could not be called off half way. `App::close` instead sends every page the event itself, shows one question on the first page that objects, and touches nothing until the user has answered. A page that says nothing for three seconds counts as stuck and gets the question too: it can never hold the window. Pages nobody has clicked or typed in have no say, as in Chromium.

## One window for links

Each normal window carries a mark with the hash of its profile's folder. An EXE started with an address looks for that mark, hands the address over with `WM_COPYDATA` and ends. The window reads it as text and passes it through `rules::from_outside`.

The saved session is still the first window's only. Every window is its own process: saving the others means telling a window closed on purpose from one closed with the browser, and never reopening one that is still open.

## Threads and callbacks

Everything runs on the window's thread. Windows and the engine can call back in while being called, so no `RefCell` borrow is held across such a call. Work asked for inside an engine callback is queued (`Later`) and done after it returns, because the engine waits for its callbacks.

## Motion

`Layout` says where things belong; `Motion` keeps where they are seen and closes part of the gap at each step, by the time gone by. Clicks, the keyboard and screen readers go by `Layout`, so nothing waits for a motion to end. A thread waits for the screen (`DwmFlush`) and posts one `WM_FRAME` each time it is asked; it sleeps when nothing moves. A step invalidates only the places that changed, and `App::paint` draws on a sheet as large as those.

## Keyboard and screen readers

Tabs and buttons are drawn, not controls, so Windows knows nothing of them by itself. `a11y::parts` lists them, in reading order, from the same `Look` that `paint::draw` receives. The keyboard walks that list (F6, arrows, Tab) and UI Automation reads it, so what is seen, reached and read cannot drift apart.

Each UI Automation object holds only which part it is and asks the window for the rest. They are not agile and declare `UseComThreading`, so calls arrive on the window's thread. Whatever a call asks to do is queued (`Later`) and done after it returns. Changes are told after painting, by comparing the list with the last one told, and only once somebody has asked for it.

## Threats

| Threat | Answer |
|---|---|
| A page attacks the computer | the engine's own sandbox and site isolation; no browser flags are changed |
| A page gives orders to the browser | messages count only when their source is `hasty://`; host objects are off |
| A page reads history or settings | other origins cannot fetch or frame `hasty://` |
| A title or address carries HTML | escaped, and the policy runs one script with a random number |
| Bookmarks brought in from another browser | its bookmark files only, read and never written; `http` and `https` only; a damaged file counts as none |
| `javascript:` or `user@host` in the bar | searched, never opened |
| A bad certificate | the engine's warning page; the lock becomes a warning for that host |
| Windows nobody clicked for | refused |
| A filter list that has been tampered with | fetched over https from its author; it can refuse, hide and pick a scriptlet, never bring code |
| An address from another program | the bar's rules, then only `http`, `https` and files of this computer; after `--link` nothing is an option |
| A site asks for camera, microphone, position | the engine's own question; for notifications, which the engine refuses in silence, ours, and only after a click |
| Words typed in the bar reach the search engine | only searches, without cookies, never from a private window; a setting stops it |
| Traces of a private window | its own engine profile in memory; no history, session or settings are written |

Offering to save passwords is on by default and can be turned off in the settings; `vault.rs` keeps them, not the engine. SmartScreen stays on.
