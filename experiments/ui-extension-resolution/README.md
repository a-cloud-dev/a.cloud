# Plugin-owned UI slot resolution fixture

Run `node --test experiments/ui-extension-resolution/resolve.test.mjs` with the
repository's Node version. Separately loaded manifests define the extension
point and its contribution; the resolver has no app-specific slot names. It
rejects ambiguous ownership, differing versions/schema identities, inactive
packages, denied per-call access and wrong-tenant contributions. Its only
renderer returns plain badge data, never plugin HTML, JavaScript or tokens.

The fixture's registry, actor, resource references and policy callback are
trusted test inputs. Matching declared schema identities is not validation of
a payload. Production must validate the declared context contract, derive the
owner and active package generation from signed admissions, and use actual
server IAM, zones and resource authorization. This test does not wire a real
UI slot, prove permission isolation of the current Worker bridge, or imply
that the present Projects UI can remove its hardcoded mount today.

## Dynamic lifecycle proof

Run `node --test experiments/ui-extension-resolution/*.test.mjs` to check the
resolver and lifecycle together. For the real DOM check, use a local Playwright
installation with `PLAYWRIGHT_MODULE` pointing to its absolute module path
and `E2E_CHROMIUM` pointing to the Chromium executable if needed:

    node experiments/ui-extension-resolution/lifecycle.browser.mjs

The browser stays on one page. Independently activated owner and contributor
snapshots populate an already mounted slot. Updating the owner invalidates the
old version immediately, and only the exact corresponding contributor fills
the new version. Removing either participant, losing authorization, or
unmounting clears the rendered result; a late old generation cannot restore
it. The only rendered output is text. The proof makes no network requests when
replacing or revoking a slot and does not execute plugin UI code.

The experimental host accepts only trusted administrative snapshots. Its
generation counters are in memory, and its synchronous policy and refresh
notifications must come from the trusted host. Context checks match an exact
flat bounded descriptor, not a general schema language. For production,
connect authenticated admissions to durable activation generations and the
server's authorized resource views, publish trusted invalidations, and expose
a generic owner mount from the UI SDK. A document still needs a mount element;
installing a plugin does not inject arbitrary DOM. This experiment neither
modifies `PluginSlotHost` nor permits first-party or third-party code to bypass
the current sandbox, isolation, or access rules.
