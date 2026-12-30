# Haya Guard app: plan

Status, 2026-12-30: version 0.1.4 is the first public one. See [What is tested](#what-is-tested).

## What it is

A proper app with its own branding, launcher icon and full interface. Installing it puts every check in place. Uninstalling removes every check and restores the PC, after asking about the intention. Windows first, Linux too.

## Main rule

**Making the guard stronger is instant. Making it weaker asks for the intention first.** Adding a blocked site takes one click. Allowing a site, pausing or uninstalling goes through the intention screen.

## Screens

| Screen | What it shows and does |
| --- | --- |
| Home | Protected or not, each layer's state, and a Repair button |
| Sites | Block a site or word; ask to allow one; mixed sites and their blocked sections |
| Reminders | Choose ayat and ahadith, add your own, preview the page |
| Alternatives | Edit the safer sites for each category |
| Settings | Private window prompt, dialog style, VPN blocking, updates |

No browsing history is kept or shown.

## Install and uninstall

- **Install:** one setup file. It backs up the current DNS and browser policies, applies the checks, tests them, and adds a Start menu entry.
- **Uninstall:** from Windows Settings or the app. It shows an ayah and asks "Are you doing this with a good intention?" **No** keeps the guard. **Yes, I have a good intention** removes everything and restores the backup.
- **Wait:** after Yes, a 5-minute countdown runs before anything is removed. It can be cancelled at any time, and closing the window cancels it.
- **Done when:** DNS, policies, firewall rules, name-resolution rules, tasks and files after uninstalling match the state before installing, checked by an automated test.

## Technology

**Rust** with Slint, and Inno Setup for the installer.

- Shared: site lists, word matching, quotes, alternatives and interface.
- Windows: the current DNS, policy, firewall and address-bar work, moved out of PowerShell.
- Linux: systemd-resolved or NetworkManager for DNS, policy files for Chrome and Brave, nftables for the firewall. Reading the address bar on Wayland is unproven and needs a test first.

## Branding

- Name: Haya Guard. Haya means modesty.
- Icon and colours: see decisions 5 and 7 below.
- Arabic: Amiri Quran (SIL Open Font License), bundled. It has every letter and mark in `quotes.json`.

## Decisions

1. **Uninstall:** Yes, then a 5-minute wait.
2. **Technology:** Rust and Slint, with an Inno Setup installer.
3. **Audience:** anyone who chooses this protection for themselves, and parents. So: no personal details or machine-specific values in the code, settings that others can change, and every quote with its source.
4. **Layout** (2026-12-31, replaces the sidebar): the window is a lowered eyelid. The day's reminder is on the lid, the state and the buttons are in the light under it, and the pages are tabs on the lid. In a question the buttons always stay in view and only the reminder scrolls. Reference: `mocks/ui/b2.html`.
5. **Icon** (2026-12-31, replaces the closed eye): an olive under its leaf, two colours, one drawing for every size and no tile. Source: `mocks/logo/olive-and-leaf*.svg`; the app uses `app/assets/haya-guard.svg`, `mark.svg` and `mark-on-dark.svg`.
6. **Animation:** the lid lowers when protected and on Home, and lifts to show a page or what needs repair (650 ms). Reminders never move. Nothing moves in the protected state, and nothing at all when Windows animations are off.
7. **Colours:** olive `#424D1E` and oil `#E6E48C`, from Surah An-Nur (24:30 and 24:35). Dark green, cream and gold were dropped as too generic.
8. **Mocks:** only the final ones are kept.
9. **Screens and wording**: never show blocked sites or words, only counts. No technical terms, no hints about ways around the block, and never tell the user to go and fix something. Wording must suit any new user, including parents. All window text is in `app/ui/text.slint`. This replaces the wording and site lists in `mocks/layout.html`.
10. **Normal use comes first** (2026-12-28): the app stays out of the way where it doesn't belong. When a stricter layer would get in the way of normal use, rely on the other layers instead.

## How the app is made

Three programs, so that one failing leaves the rest working:

| Program | Runs as | Does |
| --- | --- | --- |
| `haya-guard-service.exe` | Windows service (LocalSystem) | Puts the guards in place, checks them every 10 seconds and on every network change, keeps the waiting times and the guardian code |
| `haya-guard-watcher.exe` | Each signed-in person | Looks at the browser window in front, shows our page, asks about private windows |
| `haya-guard.exe` | The person who opens it | The window. It changes nothing itself: it asks the service |

The guards, each working without the others:

1. **Family filter** as DNS on every network, with two others to fall back on.
2. **Browser settings** in Chrome, Edge, Brave, Vivaldi, Chromium and Firefox: SafeSearch on, private DNS and proxies off.
3. **Firewall:** no other DNS server can be reached. Known VPN and proxy apps are closed.
4. **Page check** in the browser in front: address, title, words, and an offline list of 64,336 sites.
5. **Self-repair:** the service repairs the settings; Windows restarts the service; a scheduled task does so again every 5 minutes.

**Updating.** The service checks once a week and installs a signed update at its next start. The settings on the PC stay in place
meanwhile, and the old version comes back if the new one doesn't run. See [AUTO-UPDATE.md](AUTO-UPDATE.md).

**Restoring.** Before the first change to any setting, its old value goes into `C:\ProgramData\HayaGuard\journal.json`. Removing the app puts each one back, unless someone else changed it since.

**Making it weaker** always goes through the service: it asks, waits (10 seconds, or 5 minutes for removal), and needs the guardian code if one is set.

## Where things are

| Path | What |
| --- | --- |
| `engine/` | The service, the guards and the rules. `engine/data/guards.json` holds every filter, browser and address, so nothing is fixed in the code |
| `app/` | The window and the watcher. Every sentence is in `app/ui/text.slint` |
| `updater/` | Signed updates, for the service only. See [AUTO-UPDATE.md](AUTO-UPDATE.md) |
| `packaging/` | Our block page, the setup script and the licence list |
| `scripts/make-windows-setup.ps1 -Wsl` | Builds `build\Haya-Guard-Setup-<version>.exe` |
| `scripts/release.ps1` | Tries a draft release on this PC |
| `scripts/sign-update.sh` | Signs an update, on GitHub |
| `tests/setup-rehearsal.ps1` | Tries the setup script with stand-in programs, without administrator rights |
| `tests/restore-test.ps1` | The real install, repair, updates and removal, on a throwaway PC |
| `engine/examples/rehearsal.rs` | The real request handling with pretend guards, to try the window without changing the PC |

It builds in Windows: put the `mingw64\bin` folder of WinLibs (`winget install BrechtSanders.WinLibs.POSIX.UCRT`) first in `PATH`, because Rust's own `dlltool` lacks an assembler, and run cargo as usual. `engine/tools/cargo.sh` and the `-Wsl` option need WSL. `scripts/make-windows-setup.ps1` also needs `cargo-about`, for the licence list.

The site and word lists in the root folder are built into the app.

## What is tested

Tested on 2026-12-26, without administrator rights:

- **Engine:** 41 automated tests, among them: the exact registry state comes back, nothing is changed without a saved record, waits can't be skipped or kept for later, another user can't pose as the service.
- **Window:** every page, adding and removing, the waits, the guardian code, repair, and the whole removal question with its real 5 minutes.
- **Page check:** in Chrome and Brave with an empty profile and a made-up word. Our page replaced the tab within 0.4 seconds. Private windows are asked about, also when opened straight on a page.
- **Setup:** first install, update, failures at each step, a cancelled removal and a real one, with stand-in programs (`tests/setup-rehearsal.ps1`).
- **Review:** a separate agent read the guard code three times. It found 25 faults, among them ways to lose the original settings. All are fixed except the trade-off in decision 1 below and three limits: a network that blocks outside DNS and offers only public DNS servers of its own has no internet, a proxy that someone set only for themselves is ignored by the browsers, and a skilled person can still tamper with the page check in their own session.
- **Arabic:** each ayah compared by eye with `quotes.json`. The missing letters are fixed.

Tested on 2026-12-28, with 0.1.0 installed for real:

- **Blocking:** the test address and other DNS servers are blocked. Normal sites, torrent sites and Tailscale work. In Chrome, a blocked site and an 18+ word led to our page within 0.5 seconds, a private window was asked about, and nothing appeared on a normal page.
- **Watcher ended by hand:** back after 2 seconds.
- **Load over 50 seconds:** service 1.0% of one core and 16 MB, watcher 0.0% and 23 MB.
- **Found and fixed in 0.1.1:** when an ayah took two or more lines, the question was drawn over its translation. Checked by rendering all 12 reminders at three window sizes.

Tested on 2026-12-29:

- **Restart:** the app was running afterwards.
- **Found and fixed in 0.1.3:** "Back" on our page led to the blocked page and straight to ours again, so one blocked section made a whole site feel blocked. Back now goes to the page before it: 10 of 10 tries in Chrome. One earlier try, just after installing, showed our page again instead; the cause is not known.

Tested on 2026-12-30, without installing anything:

- **Updating:** the requests, the marker and the setup, with stand-in programs: a new version that doesn't run, one that can't be copied completely, files that are in use, old files that can't be kept, and a power cut that leaves a mix of two versions.

**Not tested:** a real update; repair of DNS and browser settings on a real system, the service coming back after a crash, and the real restore. `tests/restore-test.ps1` does all of that. Run it on a virtual machine or with the workflow in `.github/workflows/windows.yml`. Also untested: Edge, Firefox, Vivaldi, and closing a real VPN app.

## Decisions made while building

1. **When a network lets no filter through, its own DNS is used until a filter answers again.** Hotel sign-in pages and some company networks need this, and the PC must never be left without internet. The browser rules, the word check and the offline list stay on, and Home shows that a check needs attention. Normal use must not suffer, and the other layers cover for this one (`use_network_dns` in `engine/src/win/host.rs`).
2. **The guardian code can't be reset.** If it is lost, only someone who can repair Windows by hand gets the app off. Setting a code needs an administrator, so a child can't lock the parents out.
3. **Slint is used under GPL-3.0**, and so is Haya Guard. Its free licence would need a Slint badge in the app.
4. **No local DNS service and no hosts file.** If one failed, the PC would lose its internet or thousands of lines would stay behind. The offline list lives in the page check instead.
5. **Fallback order:** Cloudflare, AdGuard, CleanBrowsing.
6. **Questions cover only the browser window**, not the whole screen. While one is open, other browser windows are minimised.
7. **No stop button for the service, and no tray icon.** Neither helps the person, and both invite switching it off.
8. **A site blocked by mistake** opens only if the other family filters call it clean and it isn't on our own lists.
9. **If Windows Firewall is off, it stays off.** That is the user's choice, and the other guards don't need it.
10. **An administrator can still end the protection by force.** No Windows app can prevent that. For a child, use a standard account.

## Next: better alternatives

The suggestions on our page need a full overhaul, not a few more links. Not designed yet. `alternatives.json` has a few fixed links per category, chosen by a word in the address or title. They should be free, and fit what the person was looking for.

Since 0.1.4, someone who opens a copy of 1337x, The Pirate Bay, Nyaa, RuTracker or FitGirl is shown the official address (the `"copy": true` entries).

## Later

- Sign the setup file. Until then Windows shows a warning when it is opened.
- Pictures: explicit images on an ordinary page aren't recognised.
- Newer site lists without a new version of the app.
- Linux.
