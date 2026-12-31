# Handy-Test in zehn Minuten

Warum diese Liste: Die Prüfungen in `conformance/` haben den Desktop-Sync wirklich laufen lassen. Für Android und iPhone gibt es nur Nachspielen der Anfragen aus dem Quelltext der Apps. Das ist kein Test auf einem Handy. Dieser Test hier ist der echte.

Du brauchst: ein Handy mit der unveränderten Nextcloud-App (Android: Play Store oder F-Droid, iPhone: App Store), einen Rechner mit Docker, 10 Minuten.

## 1. Server starten (3 Minuten)

Im Ordner des Projekts, wie in der README, dazu gleich ein Konto:

```sh
deploy/setup.sh http://localhost:8080
docker compose -f deploy/compose.yml up -d
docker compose -f deploy/compose.yml exec acloud /app/acloud user:create handy --admin
```

Der Befehl fragt nach einem Passwort. Warte, bis `docker compose -f deploy/compose.yml ps` bei `acloud` "healthy" zeigt.

## 2. Das Handy muss den Server erreichen (2 Minuten)

Der Server hört nur auf dem Rechner selbst (`127.0.0.1:8080`). Dein Handy braucht deshalb eine Adresse mit `https://`. Zwei einfache Wege, nimm einen:

### Weg A: Cloudflare-Tunnel (kein Konto nötig, geht von überall)

Achtung: Solange der Tunnel läuft, ist dein Server unter dieser Adresse für jeden im Internet erreichbar, und der Verkehr läuft über Cloudflare. Lege zuerst das Konto aus Schritt 1 an, nimm ein starkes Passwort und Testdateien, und beende den Tunnel danach mit Strg+C. Wer das nicht möchte, nimmt Weg B.

1. `cloudflared` installieren (Mac: `brew install cloudflared`).
2. In einem zweiten Terminal: `cloudflared tunnel --url http://localhost:8080`
3. Im Terminal erscheint eine Adresse wie `https://irgendwas.trycloudflare.com`. Das ist deine Adresse.
4. Trage sie in `deploy/.env` ein: bei `APP_URL=` und bei `ACLOUD_HOST=` (nur der Name ohne `https://`).
5. `docker compose -f deploy/compose.yml up -d` (startet den Server mit der neuen Adresse).

### Weg B: Tailscale (Handy und Rechner im selben privaten Netz)

1. Tailscale auf Rechner und Handy installieren und beide anmelden.
2. Auf dem Rechner: `tailscale serve --bg 8080`. Es nennt eine Adresse wie `https://rechner.dein-netz.ts.net`.
3. Genauso in `deploy/.env` bei `APP_URL=` und `ACLOUD_HOST=` eintragen und `docker compose -f deploy/compose.yml up -d` ausführen.
4. Auf dem Handy muss die Tailscale-App eingeschaltet sein.

Prüfen: Öffne die Adresse im Browser des Handys. Du musst eine Seite von a.cloud sehen.

Das Protokoll mitlesen (lass es in einem Fenster offen). Es zeigt Warnungen und Fehler, nicht jede einzelne Anfrage:

```sh
docker compose -f deploy/compose.yml logs -f acloud
```

## 3. Android (3 Minuten)

| # | Was du tust | Es ist gut, wenn |
|---|-------------|------------------|
| 1 | App öffnen, Adresse eintragen, "Anmelden" | Keine Meldung wie "kein Nextcloud-Server", "Server zu alt" oder "unbekannte Anmeldung" |
| 2 | Der Browser öffnet sich. Als `handy` anmelden, "Zugriff erlauben" | Der Browser springt von selbst zurück in die App |
| 3 | Dateiliste abwarten | Ordner und Dateien erscheinen, dein Name und der Speicherplatz stehen oben/in den Einstellungen |
| 4 | Eine Datei im Browser des Rechners hochladen, in der App nach unten ziehen | Die Datei erscheint, lässt sich öffnen, die Vorschau zeigt sich |
| 5 | Mit dem Plus eine Datei vom Handy hochladen, danach ein Video über 100 MB | Beides kommt auf dem Server an. Das große Video läuft bis zum Ende durch |
| 6 | Datei umbenennen, in einen neuen Ordner verschieben, löschen | Jedes klappt und bleibt nach dem Aktualisieren so |
| 7 | Datei als Favorit markieren, Reiter "Favoriten" öffnen | Sie steht in der Liste |
| 8 | In der Suche einen Teil des Dateinamens eingeben | Die Datei wird gefunden |
| 9 | "Gelöschte Dateien" öffnen, die gelöschte Datei wiederherstellen | Sie ist wieder im alten Ordner |
| 10 | Eine Datei teilen als Link, Link am Rechner öffnen | Die Datei oder die Download-Seite öffnet sich |
| 11 | Einstellungen: Automatisches Hochladen für einen neuen Ordner einschalten, ein Foto machen | Das Foto liegt auf dem Server in einem Ordner, den es vorher nicht gab |
| 12 | Konto in der App entfernen | App geht zurück zum Anfang |

## 4. iPhone (2 Minuten)

| # | Was du tust | Es ist gut, wenn |
|---|-------------|------------------|
| 1 | Konto hinzufügen, Adresse eintragen, Anmelden, im Browser "Zugriff erlauben" | Die App kommt von selbst zurück |
| 2 | Dateiliste abwarten | Dateien und dein Name erscheinen |
| 3 | Foto hochladen, danach ein Video über 100 MB | Beides kommt an |
| 4 | Favorit setzen, suchen, umbenennen, verschieben, löschen, aus "Gelöschte Dateien" zurückholen | Jedes klappt |
| 5 | In der Dateien-App des iPhones: Orte, Nextcloud öffnen, eine Datei hineinkopieren | Sie erscheint auch auf dem Server |
| 6 | Konto entfernen | App geht zurück zum Anfang |

## Aufräumen

Tunnel beenden (Strg+C, oder `tailscale serve reset`), in `deploy/.env` bei `APP_URL=` und `ACLOUD_HOST=` wieder die alten Werte eintragen und `docker compose -f deploy/compose.yml up -d` ausführen.

## Wenn etwas nicht klappt

Schreib auf:

- die Nummer der Zeile in der Tabelle und was auf dem Bildschirm stand,
- die letzten 20 Zeilen aus dem Protokoll (`docker compose -f deploy/compose.yml logs --tail 20 acloud`),
- Version der App und des Handy-Systems.

Alles Weitere dazu steht in `conformance/CLIENT_ENDPOINTS.toml`: Suche dort die Stelle, an der es hakt (etwa Anmeldung, Hochladen oder Suche), dann siehst du, was die App von der Antwort erwartet.
