---
description: Let people sign in with Keycloak or another OpenID Connect provider.
---
# Sign-in providers

People can sign in with the account of your organisation. Any provider that speaks OpenID Connect works; Keycloak is the example here.

Single sign-on uses OpenID Connect with PKCE, state and a fully validated ID token. In the administration under Security you add providers; several can exist at once.

## Add a provider

1. In Keycloak create a client (client type OpenID Connect, client authentication on, standard flow on). Valid redirect URI: `<APP_URL>/auth/sso/<slug>/callback`, where `<slug>` is the short name you give the provider here, for example `keycloak`. Back-channel logout URL: `<APP_URL>/auth/sso/<slug>/backchannel-logout`.
2. In a.cloud open Administration, Security, and add a provider: the slug, a label for the button, the issuer (`https://keycloak.example.com/realms/<realm>`), the client ID and the client secret.
3. Choose how people arrive: create accounts on first sign-in, link by verified email, restrict by email domain or group. The mapping fields name the claims for user name, display name, email, quota, groups and the administrator role.
4. The login page now shows a button per provider. "Single sign-on only" turns password sign-in off for everybody except an administrator who still has a password (the emergency administrator). App passwords made before keep working. The identity provider cannot end them: disable the person in a.cloud to end them, or reset their password.

## Limits

The server refuses issuers on private or insecure addresses, so a Keycloak on `localhost` or `http` is rejected. For a test setup on one machine set `OIDC_ALLOW_PRIVATE_NETWORKS=true` in `deploy/.env`; do not set it in production. `server/tests/keycloak/` holds a Keycloak with a ready realm that the automated tests use.
