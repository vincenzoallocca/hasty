# Design

Rounded islands on a darker board, in one colour taken from the desktop: beside the Solis bar it looks like a part of it. In a tool it stays quiet: the page is what matters.

- **The colour** comes from the desktop (`tone.rs`): its strongest hue, and how vivid it is. From those two numbers `tone::colours` works out every role, dark and light. It is read on a thread of its own after the start and when the wallpaper changes, and kept in the settings, so the window opens already in it. A desktop with no colour gives greys.
- **The roles:** `board` is the ground, of the window and of the own pages; `panel` an island; `pill` the address and the open tab; `hover` and `press` a part pointed at or held down; `rim` and `line` an island's edge, above and below; `ink` and `soft` text; `accent` and `warn`.
- **Always readable:** a test over every hue keeps text and quiet text readable on every surface they lie on. A new colour goes there first.
- **The accent means now:** the open tab, the field being edited, the part that has the keyboard, a page on its way, a saved page, the one button that matters. A warning has `warn`. Never decoration, but for the initials on the start page.
- **The keyboard's ring** is 2 px of accent with 1 px of the ground's colour inside it, in the shape of the part: whatever is underneath, one of the two stands out at 3:1.
- **In a Windows contrast theme** only its own colours are used, private windows included, and the open tab takes the selection's colours.
- **Larger text** (Windows' setting) enlarges the whole window with it, so nothing is cut.
- **A private window is oxblood in both themes**, so it is never taken for a normal one.
- **Type:** Segoe UI Variable (Segoe UI where it is missing): 14 for everything, 12 for quiet facts, semibold for figures and for a page's one heading.
- **Icons:** Segoe Fluent Icons, the ones Windows itself uses. Nothing else. They are smoothed in grey: ClearType's coloured edges made a cross look red.
- **The program's icon** (`assets/hasty.svg`) is a leaning H whose bar leaves a trail, white on the red: seen on a dark taskbar and on a light one. Up to 24 pixels its strokes are thicker.
- **The line under the bar** says what happened and what to do, on two smaller lines when one is not enough. Under a page that did not come it puts the engine's reason in plain words, and leaves with that page.
- **Shapes:** an island is 13 px round and stands 4 px from the next; a card is 18; a button is round to half its height. Its edge is 1 px, lighter above, where the light falls. No shadows, blur or transparency. Only the corners are worked out pixel by pixel (`Pen::round`), at each drawing: no picture is kept.
- **What can be clicked is larger than what is seen:** tabs leave a gap to the eye and none to the hand.
- **Motion** only joins two states: a part lights up, a tab slides to its place or follows the hand, the line of a page on its way moves on to the next step the engine reports. It lasts about a fifth of a second, never delays a command, and is off when Windows' animations are off or a contrast theme is on. The page's own area never moves by degrees: every step would lay the page out again.
- **The memory figure** in the bar is the product's signature: it is always there, always true, and opens the page that explains it.
- **The start page is drawn by the window itself**, so a new tab starts no web process.
- **Own pages:** each option says what changes for whoever uses it, and answers when it is kept. One button in evidence at most: the next thing to do. What is taken out of a list can be put back; what cannot come back asks twice.
- **Words:** a control names its action; a problem says what happened and what to do.
