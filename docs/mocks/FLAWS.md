# What missed in round 1, and what round 2 does

31 December 2026.

## The owner's words

- Logo: "recommended olive under its leaf".
- Website: "B the lid".
- App window: "B ... needs a little more refinement".
- "Do not specify any site", only very generic ones like YouTube or Google, search engines and family-friendly sites.
- Passed on afterwards: no comics or similar anywhere, no hint at what was blocked or searched for, say "inappropriate content". The
  demo must be simple and understood at once, and show one thing.

## Kept

The lid, olive and oil, the headline, the typefaces, the large ayah on the closed lid, the install part, and the app's questions, waits
and order of buttons.

## Changed

| Round 1 | Round 2 |
| --- | --- |
| Demo in five scrolling steps, with a kind of content named | Three pictures: a page opens, the lid closes, the same tab is a reminder with a better place to go |
| Private window and five-minute wait in boxes of different size and height | Two stills, equal width, aligned |
| Old sidebar window on the site | The new window, large, with its own place |
| Window: a flat field, a shallow blunt curve | The website's deeper edge with its lash line, in every screen |
| Near-black or white strip under the lid | Oil by day, lit olive at night |
| State on the left, "Show checks" far on the right | One centred group with the logo |
| Small reminder in a large field | The reminder grows to fit, for all 12 |
| Tabs at the left | Tabs in the middle, in the deepest part of the lid |
| Longest ayah pushed the links out of view at 640 x 480 | The links stay in view and only the ayah scrolls |

## For the owner to decide: the app itself

- Two link groups for particular kinds of content: removed from the app on 31 December 2026, see below.
- The app, its README and its rules file still say "adult sites".
- The mocks leave out the other included groups as well (wallpapers, downloads, work), so the Alternatives page looks emptier than it is.

## The block page, 31 December 2026

The owner: "improve the blocking web pages designs", "make them match the app", and don't show "your own alternatives or libraries". Changed in the
app's source, not released: `packaging/page/blocked.html` is now the lid. Links someone adds stand with the others under one general heading.
Two link groups for particular kinds of content are gone from `alternatives.json`; those addresses are blocked as before and get the general links.
Preview: `block-page.html`.
