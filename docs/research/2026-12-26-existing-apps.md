# Does an app like Haya Guard already exist?

Researched on 2026-12-26. **Answer: no single app does all of it, so Haya Guard is built, and its lists and filters are
reused from existing free projects.**

## What was looked for

One free app for Windows that installs with one click, blocks 18+ content in every browser through several independent
guards, closes the ways around them, asks about intention with ayahs and hadith instead of only refusing, and puts the PC
back exactly as it was when it is removed.

## Nearest apps

| App | What it does well | Why it isn't enough |
| --- | --- | --- |
| [HaramBlocker](https://github.com/agaabdelgawad/HaramBlocker) | Same purpose, Windows | Closed source, very few downloads, so it can't be checked or built on |
| [Husnexa Ad & Porn Blocker](https://github.com/Husnexa/Ad-Blocker-Porn-Blocker) | Open source (MIT), Windows | First published on 2026-12-24. A VPN or a browser's own secure DNS goes around it |
| [Portcullis](https://github.com/Mrhuggies/portcullis-blocker) | Open source blocker | One kind of guard, no reminders |
| [Plucky](https://pluckyfilter.com) | Strong filter with a waiting time before changes | Paid parts, reads all encrypted traffic, not made for this audience |
| [Kahf Guard](https://kahfguard.com) | Made for Muslims, easy | Mostly a DNS filter: one guard |
| [Tech Lockdown](https://www.techlockdown.com), [Cold Turkey](https://getcoldturkey.com) | Good at self-control | Paid, need setting up by the user, and Cold Turkey needs the user to list sites |
| Covenant Eyes, Canopy, Qustodio | Mature, for families | Subscriptions, and they report what was viewed to a company or another person |

## What is reused

| Part | Source | Note |
| --- | --- | --- |
| Family filter 1 | [Cloudflare 1.1.1.3](https://developers.cloudflare.com/1.1.1.1/setup/) | Leaves YouTube unrestricted. The only one that blocks Cloudflare's own test address |
| Family filter 2 | [AdGuard Family](https://adguard-dns.io/en/public-dns.html) | Used when the first doesn't answer. Also sets YouTube to moderate |
| Family filter 3 | [CleanBrowsing Adult](https://cleanbrowsing.org/filters) | Used when the first two don't answer |
| Offline list | [StevenBlack/hosts](https://github.com/StevenBlack/hosts), porn only, MIT | 64,336 entries after joining subdomains. Shipped as fingerprints, so the app holds no readable list of names |

Larger lists exist ([HaGeZi](https://github.com/hagezi/dns-blocklists), about 315,000 names, and [OISD](https://oisd.nl),
both GPL-3). They could be added later as a download.

## Limits that no app on Windows can remove

- **An administrator can always undo it.** The app makes that slow and deliberate. For a child, the strong setup is a
  standard Windows account for the child, with a password on the parent's account.
- **Images inside apps that aren't browsers** (chats, games) aren't checked. That needs image recognition, which is a
  later step.
- **A new, unsigned setup file** makes Windows show a warning. Signing it before a public release removes that.
