# Home: the start page

Asked for by the owner on 2026-12-16: a start page in Google's style, really clean, everything important at a glance. A calm page, not a wall of tiles. Whatever has nothing to say is not shown.

## Content, top to bottom

1. Greeting with the date, and one search field.
2. Today: what the installed apps have for the day of the person, whole days first, then by time. Each line opens its place in its app.
3. Waiting for you: notices, files newly shared with me, storage nearly full. Each with its one obvious action on the spot.
4. Continue: the files and documents I worked on last, with preview.
5. The apps as a row, only those that exist. An app a zone rule blocks is shown locked.

Administrators also see a single line when the last backup is older than a week. Nothing when all is well.

## Rules

- Home stands above all apps and belongs to none (owner, 2026-12-16). No side navigation: only the a.cloud mark, the switcher and the avatar, then the centred page.
- There is exactly one start page. Files has none of its own and opens with "Meine Dateien".
- Product pages show the mark and name of the product, never a.cloud. The a.cloud mark is for Home and pages without a product.
- Home is the first entry of the switcher and the target of `/` after signing in. People can choose Files as their start page.
- One request: Inertia props from `GET /home`, all parts read in parallel in core, slow or failing parts never block the others.
- Today comes after the page: a partial reload of `agenda` asks every app that exports `acloud:shell/contributions` and that the person may open, all at the same time, for reading only. An app that does not answer within two seconds, fails or answers nonsense is left out. The day is the one in the time zone of the profile, else of the browser.
- Only what the person may see. Nothing is fetched from foreign servers.
- Phone first at 390 px: one column.
