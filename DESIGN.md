# Design

The look is HASTE's own (haste.it): near-black ink, warm paper, one red, square corners. In a tool it stays quiet: the page is what matters.

| Role | Dark | Light | Private |
|---|---|---|---|
| Tab strip | `#0a0a0a` | `#d9d5cb` | `#2a0703` |
| Bar, open tab, own pages | `#1c1b1a` | `#f2f0eb` | `#4a0d06` |
| Field | `#0a0a0a` | `#ffffff` | `#2a0703` |
| Text | `#f2f0eb` | `#0a0a0a` | `#f2f0eb` |
| Quiet text | `#a8a399` | `#57534c` | `#d9b3ac` |
| Red | `#ff5a3d` | `#d4200a` | `#ff8a73` |

A test (`paint::tests::colours`) keeps text at 7:1, quiet text at 4.5:1 and red at 3:1 on every surface.

- **Red means now:** the field being edited, the part that has the keyboard, a page on its way, a warning, a saved page. Never decoration.
- **The keyboard's ring** is 2 px of red with 1 px of the bar's colour inside it: whatever is underneath, one of the two stands out at 3:1.
- **In a Windows contrast theme** only its own colours are used, private windows included, and the open tab takes the selection's colours.
- **Larger text** (Windows' setting) enlarges the whole window with it, so nothing is cut.
- **A private window is oxblood in both themes**, so it is never taken for a normal one.
- **Type:** Segoe UI 14 for everything, 12 for quiet facts, 26 semibold for a page's one heading.
- **Icons:** Segoe Fluent Icons, the ones Windows itself uses. Nothing else. They are smoothed in grey: ClearType's coloured edges made a cross look red.
- **The program's icon** (`assets/hasty.svg`) is a leaning H whose bar leaves a trail, white on the red: seen on a dark taskbar and on a light one. Up to 24 pixels its strokes are thicker.
- **The line under the bar** says what happened and what to do, on two smaller lines when one is not enough. Under a page that did not come it puts the engine's reason in plain words, and leaves with that page.
- **Corners** are square. Lines are 1 px. No shadows, blur or gradients.
- **Motion** only joins two states: a part lights up, a tab slides to its place or follows the hand, the line of a page on its way moves on to the next step the engine reports. It lasts about a fifth of a second, never delays a command, and is off when Windows' animations are off or a contrast theme is on. The page's own area never moves by degrees: every step would lay the page out again.
- **The memory figure** in the bar is the product's signature: it is always there, always true, and opens the page that explains it.
- **The start page is drawn by the window itself**, so a new tab starts no web process.
- **Own pages:** each option says what changes for whoever uses it, and answers when it is kept. One button in evidence at most: the next thing to do. What is taken out of a list can be put back; what cannot come back asks twice.
- **Words:** a control names its action; a problem says what happened and what to do.
