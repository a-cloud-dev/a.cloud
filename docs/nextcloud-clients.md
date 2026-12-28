---
description: Connect the Nextcloud apps for phones and computers, or any WebDAV program.
---
# Connecting Nextcloud clients

1. Install the Nextcloud desktop or mobile app.
2. Enter your `APP_URL` as the server address (for a first look: `http://localhost:8080`; the mobile apps warn about plain http, see [behind Traefik](install.md#behind-traefik-for-others-to-use) for https).
3. The app opens a browser page (login flow v2). Sign in there and press the approve button.
4. The app receives an app password and starts syncing. You can revoke it later under Account, Connected apps.

Without a browser flow, create an app password on that page and use it with your user name in any WebDAV client at `/remote.php/dav/files/<user>/`. With two-factor authentication or single sign-on only, only app passwords work for WebDAV and the client protocol; administrators without a second factor keep their password under single sign-on only.
