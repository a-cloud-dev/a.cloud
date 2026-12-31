# Home: the start page

The start page shows everything important at a glance. It is a calm page, not a wall of tiles. Whatever has nothing to say is not shown.

## Content, top to bottom

1. Greeting with the date. The one search field is in the top bar.
2. Today: what the installed apps have for the day of the person, whole days first, then by time. Each line opens its place in its app.
3. Waiting for you: notices, files newly shared with me, storage nearly full. Each with its one obvious action on the spot.
4. Continue: the files and documents I worked on last, with preview.
5. The apps as a row, only those that exist. An app a zone rule blocks is shown locked.

With nothing waiting and nothing to continue, first steps are shown in place of 3 and 4.

Above all this, administrators see a single line when there is no backup yet or the last one is older than a week. Nothing when all is well.

## Rules

- Home stands above all apps and belongs to none. No side navigation: only the top bar with the a.cloud mark, search, **New** (not on a phone), assistant (if it is on), notifications, the switcher and the avatar, then the centred page. On a phone, a bar at the bottom leads to Home and Files.
- There is exactly one start page. Files opens with **My files**; its **Home** view shows files only.
- Product pages show the mark and name of the product, never a.cloud. The a.cloud mark is for Home and pages without a product.
- Home is the first entry of the switcher and the target of `/` after signing in. People can choose Files as their start page.
- One request: Inertia props from `GET /home`, all parts read in parallel in core, slow or failing parts never block the others.
- Today comes after the page: a partial reload of `agenda` asks every app that exports `acloud:shell/contributions` and that the person may open, all at the same time, for reading only. An app that does not answer within two seconds, fails or answers nonsense is left out. The day is the one in the time zone of the profile, else of the browser.
- Only what the person may see. Nothing is fetched from foreign servers.
- Phone first at 390 px: one column.
