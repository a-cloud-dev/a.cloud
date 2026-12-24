# Setting up mail programs

Thunderbird and Outlook set up an account from the e-mail address and an app password alone. a.cloud answers their lookups for every enabled mail domain (admin page, Mail) once the web server knows the mail server's name: set `MAIL_HOSTNAME` (for example `mail.example.de`) for the `acloud` service as well as for `mail`. Without it nothing is announced.

The programs sign in with an **app password** from the account's security page (`/account/security`), not with the account password. Thunderbird links that page in its setup dialog.

## What the programs get

| | Mail in | Mail out |
| --- | --- | --- |
| Thunderbird | IMAP, `MAIL_HOSTNAME`:993, TLS | SMTP, `MAIL_HOSTNAME`:465, TLS |
| Outlook (classic) | IMAP, 993, TLS | SMTP, 465, TLS |

The login is the full e-mail address. The ports 587 and 143 (STARTTLS) still work but are not announced. Contacts come from the Contacts plugin over CardDAV, at `APP_URL/remote.php/dav/`.

## DNS when the website of the domain runs elsewhere

Addresses like `henry@example.de` are the usual case, and `example.de` is often a website run by somebody else, for example a university's. The website does not need to change: the programs ask names of their own first, and those only need DNS entries that point to the a.cloud server (here `cloud.example.de`):

```
autoconfig.example.de.    CNAME  cloud.example.de.
autodiscover.example.de.  CNAME  cloud.example.de.
_carddavs._tcp.example.de.  SRV  0 1 443 cloud.example.de.
_carddavs._tcp.example.de.  TXT  "path=/remote.php/dav/"
```

The reverse proxy must answer `autoconfig.example.de` and `autodiscover.example.de` with a valid certificate. With Traefik, add the names to the router rule of a.cloud:

```
Host(`cloud.example.de`) || Host(`autoconfig.example.de`) || Host(`autodiscover.example.de`)
```

Let's Encrypt then issues the certificate for all three. The MX, SPF, DKIM and DMARC entries for receiving and sending mail are listed on the admin page for each domain.

## How each program looks

- **Thunderbird** asks `https://autoconfig.example.de/mail/config-v1.1.xml?emailaddress=…` first, then `https://example.de/.well-known/autoconfig/mail/config-v1.1.xml`. a.cloud answers both; only the first needs no change on the website. The answer names the mail servers only; an installed Contacts plugin is found through the `_carddavs` entry.
- **Outlook** (classic, Windows) posts to `https://autodiscover.example.de/autodiscover/autodiscover.xml`, after it has tried `https://example.de/autodiscover/autodiscover.xml`. The new Outlook and Outlook for Mac look IMAP accounts up through Microsoft's own service and may ask for the servers by hand; they are in the table above.
- **Apple Mail, iOS and Android** have no such lookup for own domains; enter the servers from the table by hand. With the Contacts plugin installed, contacts are found through the `_carddavs` entry.

## Sending from a home connection

When the server runs on a home or dynamic address, send through a relay: `docs/mail-relay.md`.
