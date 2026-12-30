<!-- Draft of the new README.md. When it moves to the repo root: point the logo at its final place, add the "docs/" to the links
     that start with "../", and put a real screenshot of the app where the comment below says so. -->

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="site/assets/logo-on-dark.svg">
    <img src="site/assets/logo.svg" width="96" alt="">
  </picture>
</p>

<h1 align="center">Haya Guard</h1>

<p align="center">
  <b>Blocks inappropriate content on a Windows PC, and answers with something better.</b><br>
  The same tab turns into an ayah or hadith and a better place to go.
</p>

<p align="center">
  <a href="https://github.com/MrErrorSan/haya-guard/releases/latest"><img src="https://img.shields.io/github/v/release/MrErrorSan/haya-guard?label=download" alt="Download the latest release"></a>
  <a href="https://github.com/MrErrorSan/haya-guard/blob/main/LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0-blue" alt="Licence: GPL 3.0"></a>
</p>

<!-- Screenshot: the page that takes the place of a blocked one, 720 px wide -->

Haya means modesty. You set Haya Guard up on a good day, for yourself or for your family, and then it stays out of sight. It never
logs a site or a search, and it never names on screen what it blocked.

## Install

You need Windows 10 (version 2004 or later) or Windows 11, 64-bit, and an administrator's permission.

1. **[Download the setup](https://github.com/MrErrorSan/haya-guard/releases/latest)** and open it.
2. If Windows says it "protected your PC", choose **More info**, then **Run anyway**. It says that because the setup isn't code-signed
   yet.
3. Accept the administrator prompt. The setup saves your PC's current settings, turns every check on, and adds **Haya Guard** to the Start
   menu.

**Updates:** Haya Guard updates itself. It looks for a new version once a week, checks its signature, and installs it the next time the PC
restarts, or right away with **Settings > Update now**. Your protection settings stay in place meanwhile.
[More about updates](../AUTO-UPDATE.md)

## What it does

- **Blocks inappropriate content in every app**, not only in the browser, and keeps search engines on SafeSearch.
- **Turns the blocked tab into its own page:** in your browser, an ayah or hadith takes its place, with links that fit what you were
  looking for.
- **Leaves the rest alone.** YouTube, social sites and torrent sites stay open. On mixed sites, only the adult sections are blocked.
- **Asks about your intention** before a private window. You can close it at once; to go on, you wait 10 seconds.
- **Stays on.** It checks its settings every 10 seconds and repairs them. Known VPN apps are closed while Haya Guard is on, except
  Tailscale.
- **Is yours to add to:** your own reminders, your own links, more sites and words to block. The app has 12 reminders, each with its
  source.

Making it stronger works at once. Making it weaker asks for your intention first, and waits.

## For parents

Set a **guardian code** in Settings. Haya Guard then asks for it before anyone turns protection off or removes it. Write it down: it
can't be shown again or reset.

Give your child a standard Windows account, and keep the administrator password to yourself.

## Limits

- An administrator can undo all of this. The real lock is a standard account, with the administrator password held by someone you trust.
- It reads addresses and page titles, not images.
- It acts only on the browser window in front.
- It is tested in Chrome and Brave. Edge, Firefox, Vivaldi and Chromium get the same settings, but haven't been tested yet.
- Torrents opened directly in a download app aren't checked.
- It covers this PC only, not phones.

## Questions

**A site was blocked by mistake. What now?**
Open Haya Guard, go to **Sites**, and enter it under **Blocked by mistake?** Haya Guard checks the site and opens it if it is clean.
Inappropriate content always stays blocked.

**What does it record?**
Nothing about the sites you visit or search for. Site names are looked up through a family filter run by Cloudflare, with AdGuard and
CleanBrowsing to fall back on. They see those lookups in place of your internet provider's own lookup service.

**How do I remove it?**
In Windows Settings, like any app. It asks for your intention, waits five minutes, then puts the PC back as it was before. You can cancel
until the end.

Something else? [Open an issue](https://github.com/MrErrorSan/haya-guard/issues). Please don't write the names of blocked sites in it.

## How it works

Several guards work side by side, so that one failing leaves the others on.

| Guard | What it does | Built from |
| --- | --- | --- |
| Family filter | Blocks adult sites and turns SafeSearch on, in every app | `engine/data/guards.json` |
| Exceptions | Lets useful sites through that the filter blocks | `allow-sites.txt` |
| Browser settings | Turn off private DNS and proxies; block VPN and further adult sites | `vpn-sites.txt`, `adult-sites.txt`, `adult-paths.txt` |
| Page check | Knows listed sites, words in addresses, and titles on mixed sites | `engine/data/sites.bin`, `keywords.txt`, `mixed-sites.txt`, `mixed-words.txt` |
| Our page | Takes the place of the blocked one | `packaging/page/`, `alternatives.json`, `quotes.json` |
| Private window question | Asks about the intention; nothing is saved | `app/ui/prompt.slint` |
| Firewall and VPN apps | Keep every app on the filter | `vpn-apps.txt` |
| Self-repair | Puts back what was changed | `engine/src/win/service.rs` |

- The plan, what is tested and what isn't: [APP-PLAN.md](../APP-PLAN.md)
- Goal, decisions, known gaps and rules for AI agents: [SPEC.md](../SPEC.md)

## Build from source

With [Rust](https://rustup.rs) and a MinGW toolchain (see "Where things are" in [APP-PLAN.md](../APP-PLAN.md)):

```powershell
cd engine
cargo test --lib
```

`scripts\make-windows-setup.ps1` builds the setup. The site and word lists are built into the app, so a change to them needs a new
setup.

AI agents must not remove Haya Guard for someone, or work around its questions and waits.

## Licence

[GPL-3.0](https://github.com/MrErrorSan/haya-guard/blob/main/LICENSE). Made with [Slint](https://slint.dev). Font: Amiri Quran, under the
SIL Open Font License. Qur'an translation: Saheeh International, via alquran.cloud.

Not affiliated with Microsoft. Windows is a trademark of Microsoft.
