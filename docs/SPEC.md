# Haya Guard: specification and decisions

Last updated: 2026-12-30. The goal, decisions, known gaps and rules here still hold. How the app works: [APP-PLAN.md](APP-PLAN.md).

## 1. Goal

Keep the people who use a PC away from 18+ content, by their own choice or a parent's, and turn each attempt into a reminder from the Qur'an or hadith and a better place to go.

What it must do:

1. Block explicit 18+ sites.
2. Block VPNs and similar ways around the filter.
3. Show an ayah or hadith when something is blocked.
4. Keep useful sites open, such as YouTube, social networks, manga and torrent sites.
5. On mixed sites, block only the explicit part, never the whole site.
6. Block addresses that contain 18+ words.
7. Send a blocked tab to our own page with safer alternatives. Don't open the site.
8. Ask for an intention when a private window opens, and before the app is removed.
9. Allow a site on request only if it has no explicit content.

Constraints: no third-party apps needed, Tailscale must keep working, and no browsing is logged.

## 2. How it works

See [APP-PLAN.md](APP-PLAN.md), "How the app is made". The app is the only thing that applies the guard.

Exemptions of the page check: searches for help ("quit", "addiction", "islam" and similar) on search engines and YouTube; code that detects or filters explicit content on GitHub, GitLab, npm and Hugging Face; local addresses.

## 3. Files to edit

The app is built from these files: make and install a new setup after any change. Single sites and words can be changed in the app itself.

| File | Use it to |
| --- | --- |
| `allow-sites.txt` | Open a non-adult site that the family DNS blocks |
| `adult-sites.txt` | Block an 18+ site that the family DNS misses |
| `adult-paths.txt` | Block an adult section inside an allowed site |
| `keywords.txt` | Words blocked in any address. A leading `*` matches inside longer words |
| `mixed-sites.txt`, `mixed-words.txt` | Sites whose titles are checked, and the extra words used there |
| `alternatives.json` | Safer sites by category. The first `match` wins, so `general` stays last. An entry with `"copy": true` answers a fake copy of a useful site with its official address, which must also be in `allow-sites.txt` |
| `quotes.json` | Ayat and ahadith |
| `vpn-sites.txt`, `vpn-apps.txt` | VPN sites and process names |

## 4. Decisions

| Decision | Why |
| --- | --- |
| Cloudflare family DNS, not a hosts file | Covers far more sites, is maintained, and also forces SafeSearch |
| Windows built-ins only | Nothing else to install or trust |
| Our page in the same tab, not a full-screen dialog, for websites | Less disruptive, less embarrassing on a shared screen, and useful when the block is a mistake |
| No browser extension | It can be removed in two clicks |
| No "redirect" through DNS | HTTPS sites would show a certificate warning |
| Continue unlocks after 10 seconds | An earlier version asked for 10 characters without saying so, which left people stuck |
| Torrent sites and FitGirl allowed | The family DNS blocks them by category, though they are not 18+ sites |
| Tailscale exempt | Needed for remote access |
| Cloudflare WARP blocked | It is a VPN and replaces the DNS |
| Nothing logged, and the blocked site is never named on screen | Privacy |
| Quotes fetched from a source, not written from memory | Accuracy. Qur'an: alquran.cloud (Sahih International). Hadith: the fawazahmed0 hadith-api |

## 5. Tried and rejected

- **Reading the Windows DNS cache** to notice blocked sites. Blocked answers never appear there.
- **Recognising the browser's "blocked by administrator" page** through UI Automation. The page text isn't exposed; the address is.
- **Treating a missing DNS reply as "not blocked".** It was remembered for 30 seconds and was the likely cause of an intermittent miss. No reply is no longer remembered.
- **Opening the reminder from a hidden process** without forcing it visible. The window opened invisibly.
- **AdGuard Family DNS in the browsers.** It blocked every 18+ test site, including ones Cloudflare misses, and allowed the torrent sites except Nyaa. Not used because it forces YouTube Restricted Mode and blocks analytics domains. Worth another look if a YouTube exception is possible.
- **Side effect to know:** browser private DNS is off, so browsers can't use encrypted site names (ECH). A site that a provider cuts by name may have opened before because of ECH.

## 6. Status

See "What is tested" in [APP-PLAN.md](APP-PLAN.md).

## 7. Known gaps

- An administrator can undo everything. For real protection, use a standard account, with the administrator's password held by someone trusted.
- Images aren't checked. Explicit thumbnails or names in a normal results list can show.
- Only the front browser window is checked, once a second, so a page can show briefly.
- Portable browsers aren't fully covered.
- Torrents opened directly in a download app aren't checked.
- Phones and other devices aren't covered.

## 8. Rules for AI agents

- Don't remove the app for the user, and don't answer or work around its removal question and 5-minute wait. The user does that in Windows Settings.
- If asked to weaken the block, ask for the intention first and remind with an ayah or hadith.
- Fix a wrongly blocked site by itself and keep the rest in place.
- Never log sites or searches.
- Test with `nudity.testcategory.com`, Cloudflare's safe test address, never a real 18+ site.
- Use a throwaway browser profile for live tests. The test window must be in front, or the check won't run.
