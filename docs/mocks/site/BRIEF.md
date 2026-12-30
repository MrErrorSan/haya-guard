# Haya Guard website: brief

**Round 2, 31 Dec 2026. The owner chose B, the lid: [b2.html](b2.html).** Where this part and round 1 below differ, this part wins.

- **Words:** "inappropriate content" everywhere. Nothing hints at its kind or at what was looked for.
- **Sites named:** Google, YouTube and family-friendly ones only.
- **The demo, three pictures:** "A page with inappropriate content opens." / the lid closes, with ayah 96:14 / "The same tab turns into a
  reminder. With a better place to go." The search before it is "easy dinner recipes", with made-up results.
- **Links on the app's page:** the general group only (Quran.com, Yaqeen Institute, Sunnah.com). The app shows just these when no
  other group applies.
- **Below the demo:** two stills (private window, five-minute wait), then the app's window, large. All app pictures come from
  [../ui/b2.html](../ui/b2.html), so the page can't go live before the app looks like that.
- **Logo:** the olive under its leaf, `logo/olive-and-leaf.svg`, the same file as `assets/logo.svg`.

# Round 1, 30 Dec 2026

Three landing-page mocks, each with one idea. Rules: [RULES.md](RULES.md).

## The one idea

**It lowers the gaze for you: the page you shouldn't see is replaced, in the same tab, by an ayah and a better place to go.**

No other blocker could use that sentence. They stop a page. This one answers it. The page, the pictures and the logo come from it.
The name says it too: haya means modesty.

Two readers: someone who sets it up for himself, on a good day, for a weaker one; and a parent setting up a family PC. Either
may open this site with other people in the room.

## Look

- **Colours,** from the app. The owner chose olive and oil, from Surah An-Nur (the lowered gaze, 24:30; the lamp lit with olive
  oil, 24:35).

  | Name | Hex | Job |
  |---|---|---|
  | olive | `#424D1E` | The lowered lid. Dark ground, main button on light |
  | oil | `#E6E48C` | The lamp. A strong light ground, main button on dark |
  | deep | `#23290F` | Text on light and oil; the night ground |
  | leaf | `#7C8A45` | Lines and the second tone of the mark. Not for small text |
  | white | `#FDFDFA` | Plain ground for real windows and reading |

- **Type:** Commissioner (SIL OFL), `assets/commissioner.woff2`, one variable file. Its FLAR axis makes the stems swell towards their
  ends, as a lid or an olive leaf tapers, so headings use `font-variation-settings:"FLAR" 100` and body text uses 0. It is a
  sans, so it stays away from the "cream page with a serif" look. Arabic: Amiri Quran, the app's own font,
  `assets/AmiriQuran-Regular.ttf`.
- **Inside drawn app and browser windows:** Segoe UI, as in the app.
- **Logo:** always `<img src="assets/logo.svg">` (light grounds), `assets/logo-on-dark.svg` (dark grounds). Never paste the paths,
  so that the owner can swap the mark in one place.

## Real copy

Use these words. Shorten them if the picture says it already; don't add claims.

**What it is:** Haya Guard is a Windows app that blocks inappropriate content in every app on your PC. In your
browser, an ayah or hadith takes its place, with a better place to go.

**The story:** see round 2, above. Round 1 used six steps.

The words in the app's own screens (from `app/ui/text.slint` and `packaging/page/blocked.html`):

- Page: "That page is blocked" / "It isn’t good for you. Here is something better." / the reminder / "Something better for the next ten minutes": **Quran.com** Read or listen to a few
  ayat; **Yaqeen Institute** Articles and talks; **Sunnah.com** Hadith collections.
- Private window: "What is your intention for this private window?" / "Take a moment before you go on. Your answer stays with you." /
  [Close the window] [Continue (10)]
- Removal: "Are you doing this with a good intention?" / "Removing Haya Guard ends all protection and puts this PC back as it was
  before." / [No, keep Haya Guard] [Yes, I have a good intention]. Then "Take five minutes" / "Step away for a moment. You stay
  protected until you confirm. Closing this window cancels." / 4:59 / [Keep Haya Guard]
- Home: "You’re protected" / "Every check is on." / Inappropriate content: Blocked in every app on this PC. Browsers: Safe search is on. Bypass
  protection: Apps have to use the filter. Page check: Looks at the page you open. Nothing is recorded. Self-repair: Puts everything
  back if something changes. Each: On.

**Reminders.** Copy from `quotes.json` in the repo root, word for word, Arabic included, with the reference. For these pages: 96:14
(the tab), 40:19 or 39:53 (questions), 39:53 (removal), Tirmidhi 2499 (kindness). The app picks one of 12 at random, so never claim that it
chooses one to fit the moment.

**True facts to draw on**

- In a test in Chrome, the app's page took the tab's place within half a second.
- Sites and searches are never logged. No account. The blocked site is never named on screen.
- Search engines are kept on SafeSearch. (YouTube, social sites and torrent sites stay open.)
- Mixed sites stay open; only their adult sections are blocked.
- A site blocked by mistake: enter it in the app, it is checked and opened if it is clean. Inappropriate content stays blocked.
- Add your own reminders, links and blocked sites. Making it stronger works at once; making it weaker asks first.
- Guardian code, for parents or a friend you trust: the app asks for it before anyone turns protection off or removes it.
- It repairs its settings by itself, checking every 10 seconds. No tray icon; it stays out of sight.
- Known VPN apps are closed while Haya Guard is on, except Tailscale.
- It updates itself: a weekly check, installed at the next restart. It can be switched off, after the usual question.
- Removal puts the PC's settings back as they were.
- Site names are looked up through a family DNS filter (Cloudflare's, with two others to fall back on).

**Will it work for me**

- Windows 10 (version 2004) or 11, 64-bit. Installing needs an administrator.
- Tested in Chrome and Brave. Edge, Firefox, Vivaldi and Chromium get the same settings but haven't been tested yet.
- This PC only. Phones aren't covered.

**Limits, said plainly**

- It reads addresses and page titles, not pictures.
- An administrator can undo it. For a child, or for a real lock, use a standard account and let someone you trust hold the administrator
  password.
- Say no more than this. Never explain how to get round it.

**Install**

- Button: **Download for Windows**, `https://github.com/MrErrorSan/haya-guard/releases/latest`. Under it: about 10 MB, Windows 10 or 11,
  64-bit.
- "Open the setup and accept the administrator prompt. It backs up your settings, turns every check on, and adds Haya Guard to the Start
  menu."
- The setup isn't code-signed yet, so Windows warns: **More info**, then **Run anyway**. Draw the two SmartScreen dialogs with the words to
  click marked.
- There is no terminal install and no winget package: don't invent one. A folded "Prefer to look first?" can link the source.

**Questions** (native `<details>`, 3 to 5): Can I get a site opened that was blocked by mistake? Does it record what I visit? What about
my child? How do I remove it? (From Windows Settings. It asks for your intention, waits five minutes, then puts the PC back as it was.) What
if I use a VPN?

**Footer:** Source on GitHub. Not affiliated with Microsoft; Windows is a trademark of Microsoft. Qur'an translation: Saheeh
International, via alquran.cloud. Fonts: Commissioner and Amiri Quran, SIL Open Font License.

## The variants

Same facts, different idea and composition. Each has one reference.

### A. The tab (the safe choice)

- **Idea:** one browser tab, pinned, is the whole demo. It starts as a search and turns into the app's page. Steps 1 to 6.
- **Tests:** is the plain product demo enough?
- **Hero:** headline and button on the left over a flat oil ground; the browser window, large, running off the right edge and already
  showing the app's page with the ayah. H1: **The wrong page opens. Haya Guard turns it into a better one.**
- **Reference:** iA Writer (ia.net/writer). Taken: one document-like window with real words carries the page, almost nothing around it. Not
  taken: the white page, the centred stack, the blue.

### B. The lid

- **Idea:** the page itself lowers its gaze. A full-width olive lid with one curved lower edge comes down over the browser as you scroll,
  covers the screen, and when it lifts the tab holds the ayah. The logo's leaf bows down the same way. The edge returns in one or two later sections.
- **Tests:** does one big gesture say more than a demo?
- **Hero:** full-bleed. The lid already hangs over the top half, H1 in oil on it: **It lowers the gaze for you.** Below its edge, the lit
  browser window with an ordinary search.
- Few words. In round 2: three story pictures, then two stills of equal width.
- **Reference:** Firewatch (firewatchgame.com). Taken: full-bleed flat layers with a drawn edge that cover the scene as you scroll. Not taken:
  landscape, orange, the logo lock-up.

### C. One night

- **Idea:** set it up on a good day; it's there on a hard night. The page is one evening told by the clock, from the afternoon it is set up to the next
  morning. The minutes in it are the app's real ones: half a second, 10 seconds, five minutes.
- **Tests:** does the reader's own evening sell it better than the product's screen?
- **Hero:** H1: **Set it up on a good day. It's there on a hard night.** The set-up moment by day: the app's window, "You’re protected".
- Then a list of times stays at the side with the current one dark (3:40 pm Haya Guard is set up, 11:52 pm The wrong link, 11:52 pm The same
  tab, 11:54 pm A private window, 11:56 pm Remove it?, 12:01 am Still there, 7:15 am An ordinary morning), with one window per time beside
  it. The ground changes in flat steps: white, oil, olive, deep night, and white again in the morning. At 12:01 the countdown has ended, the
  app asks "Do you still want to remove it?", and the pointer presses **Keep Haya Guard**. Say that the evening is an example, not a customer.
- **Changed while building:** no pinned story here, so that not every idea depends on one device. The set-up is at 3:40 pm.
- **Reference:** Are.na's About page. Taken: a plain list of steps beside one picture, the current step dark and the others grey. Not
  taken: its white office look, its long text.
