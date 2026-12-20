# Public plugin catalog

GitHub Pages publishes the existing site directory. The read-only App Store is
at the relative path catalog/. It is separate from the signed-in administrator
App Store and cannot discover, install or modify anything on a user's server.

## Refreshing the catalog

1. Review the public main commits of a-cloud-dev/registry and a-cloud-dev/plugins.
2. Update the two commit pins in scripts/refresh-public-catalog.py. A registry
   key rotation must be reviewed together with the a.cloud registry migration;
   do not copy the advertised public key from the registry response.
3. Run Python 3.11+ with OpenSSL 3 available:

       python3 scripts/refresh-public-catalog.py

   To reuse an existing public plugin clone, set CATALOG_PLUGINS_CHECKOUT to
   its path. Only the exact pinned commit is read from it.

4. Review the generated site/catalog/data.json and media/ diff. Commit both.
   The Pages upload workflow does not contact the registry at deployment time.

Publication and package version come exclusively from the signed official
registry. It is verified against the trusted key used by a.cloud before any
metadata is used. Public first-party manifests can supply translated text,
preview media and notes when the registry lacks rich metadata. The catalog
labels previews that come from a newer source version. Unpublished branches
and source-only plugins are not listed. The refresh mirrors only allowlisted
media, not archives or plugin code, and validates SVG for passive graphics.
No publisher credentials are needed.

## Extension marks

The administrator App Store bundles local artwork for known official registry
entries so browsing does not load external logos. These images are presentation
only: versions, installability and runtime assets still come from the registry
and the installed package. Unrecognized or custom entries use their own artwork.
After refreshing public catalog icons, keep the same files in
`server/resources/js/features/plugins/extension-marks/`; the browser store’s
asset test verifies both mirrors agree. Treat intentionally refreshed artwork
as separate from package updates; the packaged mark changes on a subsequent
publisher release.

## Browser check

With a Playwright package and Chromium installed:

    node scripts/check-public-catalog.mjs

Set PLAYWRIGHT_MODULE to the Playwright module's absolute path and E2E_CHROMIUM
to a Chromium executable when not using the default install. E2E_LOW_MEMORY=1
is available for constrained containers. CATALOG_SCREENSHOTS may point to a
directory for optional screenshots. The test serves the actual site under the
GitHub project path /a.cloud/, follows the original landing navigation, and
exercises search, category filters, German descriptions, media and changelog
markup, deep links, keyboard close, and 320 px viewport fit.

## Shared Store UI

The Pages catalog and the signed-in Store import the same React presentation
components in server/resources/js/store-ui. The real application Card and
Button primitives are used; application authorization, routing, upload,
installation and updates stay in the signed-in adapter. Pages has only links
to public documentation and source, not a local install action.

The Pages workflow bundles the standalone entry using the existing server
lockfile and Vite. Its output is site/catalog/ui (ignored); it does not fetch
a CDN script, start a server, or build the application/Office bundles.

    pnpm --dir server install --frozen-lockfile
    pnpm --dir server run build:catalog

Then run the browser check or serve the site directory normally. Rebuild when
editing the shared components. The checked-in signed catalog snapshot and
media do not depend on the React build.
