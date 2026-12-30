# Haya Guard: auto-update

**Status, 2026-12-30:** built. `tests/restore-test.ps1` tries real updates on a throwaway PC ([Testing](#testing)). The technical
contract is in `updater/README.md`.

## In short

Once a week the service checks for an update, downloads it and verifies it. It installs it the next time the service starts,
usually when the PC restarts, or when the user presses **Update now** in Settings. No administrator prompt. The DNS, browser and
firewall rules stay on during an update; the page check and the closing of VPN apps pause while the files are replaced. If the
new version doesn't run, the old one comes back.

## Decisions

| # | Decision | Why |
|---|---|---|
| 1 | The service does everything. The window only asks it | The service already has the rights, and a normal program can't change its files |
| 2 | Haya Guard stays installed for the whole PC | It protects against weak moments, so it must not be easy to change |
| 3 | GitHub signs updates after the owner's approval. The app trusts two keys: a daily one and a backup | The owner works on several PCs. Whoever takes over the GitHub account could replace the protection. |
| 4 | A check once a week, on by default, with a switch | |
| 5 | Turning the switch off goes through the usual question, wait and guardian code. Turning it on doesn't | An old version protects less over time |
| 6 | After Update now, the window stays closed | The setup closes it, and a service can't simply open a window for a person |

## Rules

- **The update adds no way to stop, remove or weaken the guard.** It doesn't touch the removal question, the waits or the
  guardian code.
- An unsigned, changed, older or equal version is never installed. The window can't name a file, an address or a version.
- DNS, browser rules and firewall rules stay in place while the service is replaced.
- **The guards are applied and the service answers before an update is started,** so an update never delays protection at start.
- **What "it runs" means:** the service answers over its pipe with the expected version, has read its settings and its record of
  the PC's old settings, and has applied the guards once. It has to answer again five seconds later, from the same process
  (added 2026-12-30: otherwise a version that crashes just after its start would pass). A network that lets no filter through
  doesn't count as a failure, and neither does a guard that reports an error.
- **Going back:** the setup keeps the three old programs, `page\blocked.html`, and `config.json` as it was after the old service
  stopped. When the new version doesn't run, or copying fails partway, it stops Windows from restarting the new service, ends it,
  puts the files back in the program folder and starts the old service from there. Kept copies are never run where they lie.
  All of the files go back, or none (added 2026-12-30). If they can't, the new ones are started and the old ones stay kept.
  A file that never changed counts as back, even when another program holds it open (2026-12-30, after a review).
- **If the old files can't be kept,** nothing is replaced, and the service runs again before the setup shows its message
  (2026-12-30: that message can wait for a person for hours).
- **`journal.json` is never put back,** because the new version may have recorded more of the PC's old settings. Every version
  must write it so that the version before can read it.
- **If the setup itself is killed,** the repair task starts the service again, 10 to 16 minutes later. The task is postponed during
  an update, never deleted. The program of 0.1.3 and older does delete it, so every setup makes the postponed task itself as
  soon as the old service has stopped (2026-12-30, after a review). What remains, only for an update from those versions: a setup
  that is killed in the second or two between the two leaves no service until a restart.
- **After a power cut in the middle** (made stricter on 2026-12-30, after a review) a new version may start that is complete but
  wasn't confirmed. If only a part was replaced, the repair task puts the old window, watcher and page back once the marker has
  expired; the service is replaced last, so it is still the old one. Three limits: an old service of 0.1.3 or older can't do
  this, so the mix stays until the next setup; Windows' list can show the other version until then; and if the power
  goes in the moment that the service's own file is being swapped, there is no service until a setup is run by hand.
- **Settings that can't be read** are taken from the copy that the setup kept, before the defaults are used (2026-12-30: the
  defaults have no guardian code). The copy is deleted when the update is over, or at the first start after it was
  interrupted, so an older one is never used. Only administrators can write there.
- **Shutting down isn't always enough** (found 2026-12-30): with Windows' Fast Startup on, services aren't started again after a
  shutdown, only after a restart. So an update can stay ready for long, and Settings says "restarts". Update now always works.
- **A failed update never undoes the guard.** Undoing everything after a failed install is only for a PC that had no Haya Guard.
- **No removal during an update.** A marker in the data folder says that an update is running and expires by itself. Until then,
  uninstalling and `--remove` refuse, and only the setup starts the service. The window never treats a service that is stopped for an
  update as a reason to skip the guardian code.
- The download is in `C:\ProgramData\HayaGuard`, which only SYSTEM and administrators can write to.
- The setup's temporary files are in that folder too, not in the shared one.
- A version that failed isn't tried again, not from the window either, because every try pauses the page check. A newer one is.
- Check now is limited, like Repair, so it can't be used to keep the service busy.
- Update now is refused while a setup runs. A setup is recognised by a name that any program can take, so any user can hold
  updates up for as long as their program runs (accepted 2026-12-30). That never stops the service, and the update stays ready.
- The service and the window have one version number, the one in `app/Cargo.toml`.
- A copy built without keys in `update-keys.txt` doesn't update itself.

## What the user sees

In Settings only: **Update automatically** (On / Off), and the version with the result of the last check and **Check now**, or
**Update now** when one is ready. No notification or tray icon. All text is in `app/ui/text.slint`.

## Done when

- **U1** With a newer signed version, the service downloads it, and Settings says it is ready.
- **U2** The next start of the service installs it with no prompt. Update now does it at once.
- **U3** Settings, reminders, the guardian code and the saved record of the PC's old settings are kept.
- **U4** A changed file, a wrong key, another app's file, or the same or an older version is never installed.
- **U5** If copying, the setup or the new service fails, the old service runs again with its settings, and the guards are on.
- **U6** Removal and every other way of making the guard weaker need the same question and wait as before.
- **U7** With the switch off, the service makes no update check except for Check now.
- **U8** While an update runs, uninstalling is refused, and it works as before afterwards.

## Where things are

| Path | What |
|---|---|
| `updater/` | Checks, downloads, verifies and starts the setup. A copy: don't change it here |
| `engine/src/win/updates.rs` | Joins it to the service: names, keys, and what the window sees |
| `engine/src/win/install.rs` | The marker, the postponed task, and whether a version runs |
| `engine/update-keys.txt` | The public keys |
| `packaging/windows/HayaGuard.iss` | Keeping the old version and going back |

## Testing

Unit tests in `engine/` and `updater/`, and `tests/setup-rehearsal.ps1`, run on any PC. The real update runs only on a
throwaway PC, never on the owner's installed copy: `tests/make-test-updates.ps1` makes setups with a test key and a test
address (`HAYA_TEST_KEY`, `HAYA_TEST_FEED`), and `tests/restore-test.ps1 -Updates` tries them. The workflow in
`.github/workflows/windows.yml` does both.

## Publishing an update

1. Raise the version in `app/Cargo.toml` and in `app/Cargo.lock`, commit, and push the tag `v<version>`. The workflow tests it, makes a
   draft release and waits for the owner.
2. Try the draft: `scripts/release.ps1 <version>` installs it on this PC, after asking. It refuses a test setup, which says so in its
   version information.
3. Approve the run on GitHub. It signs the setup and publishes. The first version with keys is installed by hand.

The daily key and its password are secrets of the GitHub environment `release`. The owner keeps a copy of both keys.
