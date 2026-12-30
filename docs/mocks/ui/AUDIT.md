# Haya Guard window: what is wrong today, and what the mocks change

30 Dec 2026. Read from the source, not from the running app. Heights were measured in `current.html`, a recreation made from the
same sizes, so they can be a few pixels off. Contrast is calculated from `theme.slint` (WCAG 2.2: text 4.5:1, control edges 3:1).

| File | What |
| --- | --- |
| [current.html](current.html) | Today's window, recreated |
| [a.html](a.html) | **A.** Keeps the sidebar. The state is one sentence, the reminder gets the room. The safe choice |
| [b.html](b.html) | **B.** The window is a lowered lid. **Departs from decision 4:** tabs on top, no sidebar |

The dark bar outside the window switches screen, state, theme, window size and reminder. Links work too:
`b.html?screen=home&state=one&theme=dark&size=narrow&q=10`. Add `&bare` to hide the bar.

## Problems, worst first

Short names: `app` = `app/ui/app.slint`, `controls` = `app/ui/controls.slint`, `main` = `app/src/main.rs`.

### It says something untrue, or hides the choice

1. **No answer from the service looks like total failure.** `main:116` turns "no answer" into five checks that are off, so Home says
   "5 checks need repair" while the settings on the PC are still in place. *Fix: a state of its own, "Haya Guard isn't answering", saying
   that what was set up stays. It needs one new property.*
2. **The buttons of a question can be below the window.** The reminder, the question and the buttons are one scrolling column
   (`app:298-349`, `prompt.slint:25-64`). At 640 × 480 with ayah 14:22 the question and both buttons are out of sight (buttons end at 587
   of 480 px), and with 39:53 they end at 466, just inside. *Fix: the question and its buttons are pinned to the bottom; only the
   reminder scrolls.*
3. **"Repairing…" lasts 4 seconds, whatever happens** (`main:295-298`). A repair may take minutes, so the button comes back and looks as if
   it failed. The heading keeps saying "needs repair" all along (`app:149`). *Fix: stay in a "Repairing…" state until the checks are
   on, with a limit of a few minutes, and say that the window can be closed.*
4. **Settings can stay empty and offer the wrong thing.** They are asked for once at the start and after an action (`main:279`,
   `137`, `498`), but never by the 4-second timer (`main:524-527`). If the service starts late, the switches and reminders are missing until the
   window is reopened, and "Set up a code" shows even if one is set (`app:259`, `281`). *Fix: ask again until there is an answer, and
   say so meanwhile.*

### It loses the person's work or place

5. **What you typed is wiped before the answer comes.** Block (`app:182-183`), Add reminder (`226`), Add link (`250`) and Set code
   (`288`) clear their fields at once, then may say "Check the spelling and try again". *Fix: clear only on success, or when the
   answer is "adult content".*
6. **Results appear away from the eye.** "Keep at least one reminder on" is shown at the top of the page (`app:202`), up to 2,000 px above the
   switch that caused it. After a question, the page is built again and starts at the top (`app:120`, `298`), so at 640 × 480 "The code
   is removed" is below the fold. *Fix: the result replaces the hint under its own control, and the page returns to that place.*
7. **Keyboard focus is lost.** Every action replaces the whole list (`main:56-77`), and Slint then rebuilds its rows, so focus on a
   reminder or setting switch is gone after each press. A question sets no first focus in the main window (only `prompt.slint:23` does). Esc does nothing.
   *Fix: update rows in place, focus the keeping button, and let Esc mean "keep".*
8. **Enter works in 2 of 8 fields** (`app:182`, `193`), and in the first it also sends an empty field, because it skips the button's check. *Fix:
   Enter does what the button beside the field does, under the same condition.*

### It is hard to use or read

9. **Reminders is one page 2,318 px tall** at 920 × 680: 12 full quotes with switches, and "Add your own" at 2,160 px (`app:203-228`).
   *Fix: a list of references with the first words of each, one reminder open, and adding at the top.*
10. **Home spends its space on five "On" rows.** They take 310 px to repeat "Every check is on" (`app:165-169`). The reminder is an
    afterthought from 465 px down (`170-171`), and at 640 × 480 it is cut off. When something is wrong, the bad row looks like the good ones and still says "Safe search is on" beside "Needs repair". *Fix: one
    sentence for the state, the checks on request, only the broken ones by themselves with what is wrong, and the reminder large. When these
    need the room, the reminder is left out. It is never cut to fit beside them.*
11. **Fields have no visible label.** The placeholder is the label (`controls:157-167`) and disappears with the first letter. *Fix: a
    label above, an example below.*
12. **Edges of fields and buttons are too faint:** 1.42:1 on white and 1.30:1 on the page in light, 1.47:1 and 1.79:1 in dark
    (`theme.slint:11`, `controls:54`, `135`). *Fix: a separate edge colour, 3.7:1 light and 5.1:1 dark; plain buttons get a fill.*
13. **Countdown text fades out.** Disabled buttons are 55% see-through (`controls:56`): "Close (5)" is 2.67:1 and "Continue (10)" 3.71:1 in light.
    These are words to read, not only switched-off buttons. *Fix: muted text on a plain fill, at least 5.4:1.*
14. **"Turn off this protection?" doesn't say which one** (`text.slint:102`, used for both switches). *Fix: name it. These are the
    app's own switches, not blocked sites.*
15. **The five-minute wait is empty.** It is the only question without a reminder (`app:307`), when there is the most time to read. *Fix: a
    reminder during the wait, a new one each minute, with no movement.*
16. **The block page sounds like a telling-off, and its help is low.** "It isn't good for you" (`blocked.html:38`, `text.slint:128`) is
    also wrong when a page was blocked by mistake. The first link ends at 533 of 660 px with the shortest ayah and at 862 with the
    longest. *Fix: "Here is something better", and the links close to the reminder.* How far that goes:

    | First group of links in view | Shortest ayah | Longest ayah (14:22) |
    | --- | --- | --- |
    | A, links beside the reminder | both sizes | both sizes. In the small window the rest of the ayah needs scrolling |
    | B, links below the lid | both sizes | large window only. **Not fixed at 640 × 480:** the ayah stays whole and the links need scrolling |
17. **Dark surfaces hardly rise:** 1.22:1 between page and surface (`theme.slint:7-8`), and the eye's tile is 1.66:1 on the page. *Fix: a darker
    ground, with control and field fills either side of it.*

### Smaller

18. Home jumps: the five rows arrive after the first check and push the reminder down by 310 px (`app:58`, `165`).
19. The sidebar keeps 200 px at 640 px wide (`app:122`). *Fix: 148 px below 760, or tabs.*
20. Pages are five Tab stops without arrow keys, though announced as tabs (`app:22`, `26-31`).
21. "Bypass protection", "Apps have to use the filter" and "Page check" (`text.slint:9-13`) are technical, and the first hints at ways round (decision 9).
22. "Without the code, nobody can turn protection off" (`text.slint:88`) isn't true: an administrator can still undo it. *Fix: say what the
    app does, which is ask for the code.*
23. A guardian code that is too short is answered with "Check the spelling" (`text.slint:135`). *Fix: "Use at least 4 characters."* Not drawn.
24. Red on "Uninstall" and "Remove now" (`app:294`, `347`) draws the eye to the wrong button. *Fix: a plain button.*

## Keep

- The question, the 10 seconds, the 5 minutes, the guardian code, and keeping as the first, main button. All unchanged in both mocks.
- Only counts of blocked sites and words. State always in words, never by colour alone.
- All text in one file. The tall box for Arabic (`controls:199-227`). The page following keyboard focus (`controls:239-244`).
- Roles and names for screen readers, the 2 px focus ring, and no movement when Windows animations are off.
- Text contrast is already good: body 13.5:1 or better, muted 5.9:1 or better on the page, in both themes.
- The prompt covers exactly the browser window. The smaller box in SPEC section 9 isn't approved, so it isn't drawn.

## What replaces the animated eye (decision 6)

One movement of 650 ms when the state changes, none while it stays the same, no blinking.

- **A:** the mark's own leaf. It bows over the olive when protected, is half raised while checking or repairing, and raised while something needs
  repair. Three `Path`s, and one rotation of the leaf about the point where it meets the stalk, so no gap opens there. It is a small sign:
  the sentence beside it carries the state.
- **B:** the lid itself. Its edge hangs low when protected, is straight while checking or repairing, and rises by about a quarter of the
  window when something needs repair. What is wrong and the repair button stand in the light below it. One
  `Path` whose edge height and curve are animated. The logo stays still, so this works with any logo.

A's moving mark is a copy of the logo's three paths in `data.js`. If the logo changes, copy them again.

## Wording changed

| Today | In the mocks |
| --- | --- |
| Browsers: Safe search is on | Search: Safe search stays on |
| Bypass protection: Apps have to use the filter | Other apps: They follow the same protection |
| Page check: Looks at the page you open. Nothing is recorded | Open pages: Checked as you browse. Nothing is recorded |
| Puts everything back if something changes | Anything that changes is put back |
| Haya Guard repairs itself within a few minutes. | The rest is on. Haya Guard repairs itself within a few minutes. |
| (heading unchanged while repairing) | Repairing… This can take a few minutes. You can close this window. |
| 5 checks need repair (no answer) | Haya Guard isn't answering. What was set up stays in place. Haya Guard starts again by itself within a few minutes. [Start it now] |
| (Settings half empty) | Your settings can't be shown right now. They are kept, and appear here as soon as Haya Guard answers. |
| (rows that need repair keep their usual text) | Adult sites: Its setting isn't in place. Search: Safe search isn't set in every browser. Other apps: A setting for other apps is missing. Open pages: The check of open pages isn't running. Self-repair: The regular repair isn't set up |
| Today's reminder | (no heading: the reminder speaks for itself) |
| (new) | Show checks / Hide checks |
| A site or a word, for example game.com | Label "Site or word", hint "For example game.com" |
| The site or word to open | Label "Site or word to open" |
| Blocked. It can take a moment in pages that are already open. | Blocked. Pages that are already open can take a moment. |
| Enter the site or word. Haya Guard checks it first. Adult sites always stay blocked. | It is checked first. Adult sites always stay blocked. (B: Haya Guard checks it first.) |
| (nothing) | You haven't added any. / This can take a few seconds. |
| The words that help you | Words that help you |
| Your own suggestions. These are always shown first. | Your own, always shown first. Then: Included |
| Name, for example My library / Address, for example library.com | Labels "Name" and "Address", hint "For example My library, library.com" |
| Check the spelling and try again (a link) | Check the address and try again |
| (no heading over the switches) | Protection |
| Keeps the filter working in every app | Keeps protection working in every app |
| Looks for a new version once a week and installs it when this PC restarts | Once a week, installed when this PC restarts |
| Set up a code: Windows asks for the administrator first [Continue] | No code yet: For parents, or a friend you trust. … [Set up a code] |
| Without the code, nobody can turn protection off or remove Haya Guard. | Haya Guard asks for it before anyone turns protection off or removes it |
| A code is set | The same, with the line above under it |
| Choose a code, at least 4 characters / Enter the guardian code | Labels "New code, at least 4 characters" and "Guardian code" |
| Write the code down somewhere safe. | Write it down somewhere safe. |
| Turn off this protection? | Turn off the private window question? / Turn off closing apps that hide browsing? |
| It isn't good for you. Here is something better. | Here is something better. |
| It isn't good for you. Take a short break and come back to something better. | Take a short break and come back to something better. |

"My father: Call home first." is sample text for someone's own reminder. Version 0.1.5 is a sample too.

## For the owner to decide

1. **A or B.** B gives up the sidebar chosen in decision 4.
2. **Should the block page say where to go when a page was blocked by mistake?** It would help with real mistakes, but it is also an
   invitation in a weak moment. Left out.
3. **"Start it now"** opens the Windows administrator question, as "Repair now" already does when the service is gone. It could be left
   out, because the service comes back by itself.

## Building it in Slint

- Shapes are rectangles, paths, text and images. No blur, no masks, no gradients.
- B's coloured title bar needs one Windows 11 call (`DwmSetWindowAttribute`, caption and text colour). On Windows 10 the bar stays as it is and the lid starts below it.
- Sizes follow Windows 11: titles 28/36, questions 20/28, text 14/20, details 12/16, in Regular and Semibold. Reminders have their own sizes.
- Headings use Segoe UI Variable Display, text Segoe UI Variable Text. Windows 10 lacks both, so choose Segoe UI there at the start.
- Balanced line breaks in the mocks are a browser feature. In Slint the last line of a quote may be shorter.
