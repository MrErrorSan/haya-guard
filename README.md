<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="app/assets/mark-on-dark.svg">
    <img src="app/assets/mark.svg" width="96" alt="Haya Guard logo: an olive under its leaf">
  </picture>
</p>

<h1 align="center">Haya Guard</h1>

<p align="center">
  <b>Blocks inappropriate content on a Windows PC, and answers with something better.</b><br>
  In your browser, the same tab turns into an ayah or hadith and a better place to go.
</p>

<p align="center">
  <a href="https://mrerrorsan.github.io/haya-guard/"><img src="https://img.shields.io/badge/website-visit-blue" alt="Visit the website"></a>
  <a href="../../releases/latest"><img src="https://img.shields.io/github/v/release/MrErrorSan/haya-guard?label=download" alt="Download the latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0-blue" alt="Licence: GPL 3.0"></a>
</p>

<p align="center">
  <img src="docs/screenshots/home.webp" width="560" alt="Haya Guard's window: an ayah on a lowered olive-green lid, and under it the words You're protected">
</p>

<p align="center"><sub>The picture shows the next version. In 0.1.4 the window looks older, and protects the same way.</sub></p>

*Haya* means modesty. You set Haya Guard up once, for yourself or for your family, and then it stays out of sight. It never logs
a site or a search, and it never names on screen what it blocked.

## Install

You need Windows 11, or Windows 10 version 2004 or later, 64-bit, and an administrator's permission.

1. **[Download the setup](../../releases/latest)** and open it.
2. If Windows says it "protected your PC", choose **More info → Run anyway**. It says that because the setup isn't code-signed
   yet.
3. Accept the administrator prompt. The setup saves your PC's current settings, turns every check on, and adds **Haya Guard** to
   the Start menu.

Prefer a command? Paste this into PowerShell. It downloads the latest setup, checks it and opens it:

```powershell
irm https://raw.githubusercontent.com/MrErrorSan/haya-guard/main/install.ps1 | iex
```

**Updates:** Haya Guard updates itself. It looks for a new version once a week and installs it the next time the PC restarts, or
right away with **Settings → Update now**. [More about updates](docs/AUTO-UPDATE.md)

## What it does

- **Blocks inappropriate content in every app**, not only in the browser, and keeps search engines on SafeSearch.
- **Turns the blocked tab into its own page:** an ayah or hadith takes its place, with links to better places to go.
- **Leaves the rest alone.** YouTube and social sites stay open.
- **Asks about your intention** before a private window. You can close it at once; to go on, you wait 10 seconds.
- **Stays on.** It checks its settings every 10 seconds and repairs them. It closes known VPN apps, except Tailscale.
- **Is yours to add to:** your own reminders, your own links, and more sites and words to block.

Making it stronger works at once. Making it weaker asks for your intention first, and waits.

## For parents

Set a **guardian code** in Settings. Haya Guard then asks for it before anyone turns protection off or removes it. Write it down:
it can't be shown again or reset.

Give your child a standard Windows account, and keep the administrator password to yourself.

## What it can't do

- An administrator can undo all of this. The real lock is a standard account, with the administrator password held by someone you
  trust.
- It reads addresses and page titles, not images.
- It acts only on the browser window in front.
- It is tested in Chrome and Brave. Edge and Firefox haven't been tested yet.
- Torrents opened directly in a download app aren't checked.
- It covers this PC only, not phones.

## Questions

**A site was blocked by mistake. What now?**
Open Haya Guard, go to **Sites**, and enter it under **Blocked by mistake?** Haya Guard checks the site and opens it if it is
clean.

**What does it record?**
Nothing about the sites you visit or search for. Site names are looked up through a family filter run by Cloudflare, with AdGuard
and CleanBrowsing to fall back on. They see those lookups in place of your internet provider's own lookup service.

**How do I remove it?**
In Windows Settings, like any app. It asks for your intention, waits five minutes, then puts the PC back as it was. You can
cancel until the end.

Something else? [Open an issue](../../issues). Please don't write the names of blocked sites in it.

---

## For developers

### How it works

Several guards work side by side, so that one failing leaves the others on.

| Guard | What it does | Built from |
|---|---|---|
| **Family filter** | Blocks sites and turns SafeSearch on, in every app | `engine/data/guards.json` |
| **Exceptions** | Lets useful sites through that the filter blocks | `allow-sites.txt` |
| **Browser settings** | Turn off private DNS, proxies and Tor; block VPN and further sites | `vpn-sites.txt`, `adult-sites.txt`, `adult-paths.txt` |
| **Page check** | Knows listed sites, words in addresses, and titles on mixed sites | `engine/data/sites.bin`, `keywords.txt`, `mixed-sites.txt`, `mixed-words.txt` |
| **Our page** | Takes the place of the blocked one | `packaging/page/`, `alternatives.json`, `quotes.json` |
| **Private window question** | Asks about the intention; nothing is saved | `app/ui/prompt.slint` |
| **Firewall and VPN apps** | Block other DNS servers and close known VPN apps | `vpn-apps.txt` |
| **Self-repair** | Puts back what was changed | `engine/src/win/service.rs` |

What is tested and what isn't is in [the plan](docs/APP-PLAN.md). The goal, decisions, known gaps and rules for AI agents are in
[the spec](docs/SPEC.md).

### Build from source

With [Rust](https://rustup.rs) and a MinGW toolchain (see "Where things are" in [the plan](docs/APP-PLAN.md)):

```powershell
cd engine
cargo test --lib
```

`scripts\make-windows-setup.ps1` builds the setup. The site and word lists are built into the app, so a change to them needs a
new setup.

AI agents must not remove Haya Guard for someone, or work around its questions and waits.

## Licence

[GPL-3.0](LICENSE). Made with [Slint](https://slint.dev). Font: Amiri Quran, under the SIL Open Font License. Qur'an translation:
Saheeh International, via [alquran.cloud](https://alquran.cloud).

Not affiliated with Microsoft. Windows is a trademark of Microsoft.
