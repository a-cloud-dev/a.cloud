---
description: Let people sign in with Keycloak or another OpenID Connect provider.
---
# Sign-in providers

People can sign in with the account of your organisation. Any provider that speaks OpenID Connect works; Keycloak is the example here.

Single sign-on uses OpenID Connect with PKCE, state and a fully validated ID token. In the administration under Security you add providers; several can exist at once.

## Add a provider

1. In Keycloak create a client (client type OpenID Connect, client authentication on, standard flow on). Valid redirect URI: `<APP_URL>/auth/sso/<slug>/callback`, where `<slug>` is the short name you give the provider here, for example `keycloak`. Back-channel logout URL: `<APP_URL>/auth/sso/<slug>/backchannel-logout`.
2. In a.cloud open Administration, Security, and add a provider: the slug, a label for the button, the issuer (`https://keycloak.example.com/realms/<realm>`), the client ID and the client secret.
3. Choose how people arrive: create accounts on first sign-in, link by verified email, restrict by email domain or group. The mapping fields name the claims for user name, display name, email, job title, department, quota, groups and the administrator role. Job title and department are off until you name a claim. If a claim is a list, its first text counts. What a provider delivers cannot be changed by hand, by the person or by an app, and shows where it comes from. It is free again when the claim is removed from the provider, the provider is switched off or deleted, the account is unlinked, or the claim is missing at the next sign-in, which also empties the field. If the provider sends something that is no text, or cannot be asked for it, people still sign in and keep what was delivered before.
4. The login page now shows a button per provider. "Single sign-on only" turns password sign-in off for everybody except an administrator who still has a password (the emergency administrator). App passwords made before keep working. The identity provider cannot end them: disable the person in a.cloud to end them, or reset their password.

## Wrong passwords

Wrong passwords are counted per account, whatever address they come from: 30 in an hour and 100 in a day, for the web form and for WebDAV and OCS together. A name nobody has is counted the same way. After that a password is refused before it is checked, unless it comes from a place the account is known from:

- a browser that completed a sign-in, second factor included. It holds a cookie with a random value that says nothing about anybody. Several accounts can share it.
- a network (an IPv4 address, or an IPv6 /64) the account completed a sign-in from, or used an app password from.

Such a place has its own limit of 30 wrong passwords in an hour, so strangers cannot lock a person out. A right password on its own makes nothing known. Passkeys, single sign-on and app passwords are not affected.

What stays: during such an attack, somebody on a new network with a new browser cannot sign in with the password. An administrator setting a new password lifts the pause. There is no password reset by mail.

Places are forgotten 90 days after the last completed sign-in from them (an app password keeps its network known as long as it is used; "remember me" restoring a sign-in does not count), and all at once when the password is changed or reset, when the person signs out everywhere else, and when the account is disabled. They are deleted with the account. The data export does not contain them, as it contains no sign-ins. No page shows known browsers and networks yet.

The network is the address a.cloud sees. Behind a reverse proxy, set `TRUSTED_PROXIES`, or every sign-in comes from the proxy and all visitors count as one known network.

## Wrong second-factor codes

Besides the limits per quarter of an hour, an account takes at most 100 wrong codes a day from networks it is not known from. Then codes from new networks are paused, and a notice tells the owner that somebody knows the password. A known network and passkeys keep working.

## Confirmation

Handing out access asks for a fresh confirmation, no older than five minutes: resetting somebody's password or second factor, creating or promoting an administrator, adding, changing or removing a sign-in provider and its settings, and unlinking a provider from the own account. An administrator who signs in only over a provider and has no password, authenticator or passkey signs in again to confirm.

## Limits

The server refuses issuers on private or insecure addresses, so a Keycloak on `localhost` or `http` is rejected. For a test setup on one machine set `OIDC_ALLOW_PRIVATE_NETWORKS=true` in `deploy/.env`; do not set it in production. `server/tests/keycloak/` holds a Keycloak with a ready realm that the automated tests use.
