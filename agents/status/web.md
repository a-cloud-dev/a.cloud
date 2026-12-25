# web: state of the work

Branch `platform2/web-next`. Newest first. "Green" is said only of what ran.

- Joined: the finished state of `platform2/web-lean` (5c9cf07f) and `platform2/web-admin-forms` (eefedf8e).
- B 8: d23c9de2, one menu of suggestions; its test red 5 of 9 on the old code. B 4a: cd2d9fe7. B 4b: 6e45d408, every part of `ui` reads its own words.
- C: AI, sending and rules saved as visits. Server tests red on the old code (9 of 16, and the AI test), green now.
- Security: the client secret of a sign-in provider could remain in the session after a refused form. Mended in eefedf8e, test seen red.
- Words: the texts drawn by all 125 dom test files, English and German, before and after 4a and 4b: only made-up texts of tests differ.
- Ran on 9ae16c70: tsc 0, eslint 0, vitest 1,544 passed, `cargo xtask verify` 18 passed.
- Under way (A): only the chosen language loads, parts of a page load alone, the list tells its whole length.
- Did not run yet: browser suites, WebKit, clippy, the server tests on the joined state, measurements.
