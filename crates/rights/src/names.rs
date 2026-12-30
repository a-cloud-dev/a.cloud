use crate::outgoing::{ANYWHERE, LOOKUPS, SOMEWHERE};
use crate::ports::PORT_CAPABILITIES;

pub const SERVICE_IDENTITY_CAPABILITY: &str = "service-identity";
pub const DEVICE_STORE_CAPABILITY: &str = "acloud:device-store";

pub(crate) struct Capability {
    pub(crate) name: &'static str,
    pub(crate) english: (&'static str, &'static str),
    pub(crate) german: (&'static str, &'static str),
}

const fn declared(
    name: &'static str,
    english: (&'static str, &'static str),
    german: (&'static str, &'static str),
) -> Capability {
    Capability {
        name,
        english,
        german,
    }
}

pub(crate) const CAPABILITIES: [Capability; 32] = [
    declared(
        PORT_CAPABILITIES[0],
        (
            "Accept connections from outside on port {port}",
            "Devices and programs that reach your server can talk to this app there",
        ),
        (
            "Verbindungen von außen auf Port {port} annehmen",
            "Geräte und Programme, die deinen Server erreichen, können dort mit dieser App sprechen",
        ),
    ),
    declared(
        PORT_CAPABILITIES[1],
        (
            "Accept connections from outside on port {port}, also without encryption",
            "Devices and programs that reach your server can talk to this app there, and others on the way may read along",
        ),
        (
            "Verbindungen von außen auf Port {port} annehmen, auch unverschlüsselt",
            "Geräte und Programme, die deinen Server erreichen, können dort mit dieser App sprechen, und andere auf dem Weg können mitlesen",
        ),
    ),
    declared(
        ANYWHERE,
        (
            "Connect to any server on the internet on port {port}",
            "It chooses the servers itself. Addresses of this server and private networks are refused; public addresses of your own network you can add under Network & zones",
        ),
        (
            "Mit jedem Server im Internet auf Port {port} verbinden",
            "Die App wählt die Server selbst. Adressen dieses Servers und private Netze werden abgelehnt; öffentliche Adressen deines eigenen Netzes kannst du unter Netzwerk & Zonen ergänzen",
        ),
    ),
    declared(
        SOMEWHERE,
        (
            "Connect to {host} on port {port}",
            "Only there. Addresses of this server and private networks are refused",
        ),
        (
            "Mit {host} auf Port {port} verbinden",
            "Nur dorthin. Adressen dieses Servers und private Netze werden abgelehnt",
        ),
    ),
    declared(
        LOOKUPS,
        (
            "Look up names on the internet",
            "For example to find the server of an address. The names it asks for can be seen by others",
        ),
        (
            "Namen im Internet nachschlagen",
            "Zum Beispiel um den Server einer Adresse zu finden. Welche Namen sie nachschlägt, können andere sehen",
        ),
    ),
    declared(
        "serve",
        (
            "Answer programs at {host}",
            "Calendar, sync and other programs talk to it there with an app password",
        ),
        (
            "Programmen unter {host} antworten",
            "Kalender-, Abgleich- und andere Programme sprechen es dort mit einem App-Passwort an",
        ),
    ),
    declared(
        "read-all",
        (
            "Ask each person to read all their files of type {host}",
            "Nothing is read before the person agrees. Then the app may read, but not change them",
        ),
        (
            "Jede Person fragen, ob alle ihre Dateien vom Typ {host} gelesen werden dürfen",
            "Ohne Zustimmung der Person wird nichts gelesen. Danach darf die App sie lesen, nicht ändern",
        ),
    ),
    declared(
        "http",
        (
            "Connect to {host}",
            "Exchanges data with this address outside your server",
        ),
        (
            "Mit {host} verbinden",
            "Tauscht Daten mit dieser Adresse außerhalb deines Servers aus",
        ),
    ),
    declared(
        SERVICE_IDENTITY_CAPABILITY,
        (
            "Act under its own name",
            "Works even when nobody is signed in",
        ),
        (
            "Unter eigenem Namen handeln",
            "Arbeitet auch, wenn niemand angemeldet ist",
        ),
    ),
    declared(
        "acloud:platform/identity",
        (
            "Know who is using it",
            "Your name and groups, so it can greet and address you",
        ),
        (
            "Wissen, wer es benutzt",
            "Dein Name und deine Gruppen, um dich anzusprechen",
        ),
    ),
    declared(
        "acloud:platform/authorization",
        (
            "Share its entries with people",
            "Who may see them follows your sharing",
        ),
        (
            "Seine Einträge mit Personen teilen",
            "Wer sie sieht, richtet sich nach deinen Freigaben",
        ),
    ),
    declared(
        "acloud:platform/sql",
        (
            "Keep its own database",
            "Kept on your server, apart from other apps",
        ),
        (
            "Eine eigene Datenbank führen",
            "Bleibt auf deinem Server, getrennt von anderen Apps",
        ),
    ),
    declared(
        "acloud:platform/config",
        ("Read its settings", "What an administrator set for it"),
        (
            "Seine Einstellungen lesen",
            "Was die Verwaltung dafür eingestellt hat",
        ),
    ),
    declared(
        "acloud:platform/events",
        (
            "Tell other apps when something happens",
            "They only hear it when you allow it",
        ),
        (
            "Anderen Apps Bescheid geben, wenn etwas passiert",
            "Sie hören es nur, wenn du es erlaubst",
        ),
    ),
    declared(
        "acloud:platform/jobs",
        (
            "Work in the background",
            "For example at a set time, also when nobody has it open",
        ),
        (
            "Im Hintergrund arbeiten",
            "Zum Beispiel zu festen Zeiten, auch wenn es niemand geöffnet hat",
        ),
    ),
    declared(
        "acloud:platform/notifications",
        (
            "Send you notifications",
            "Only about things you are allowed to see",
        ),
        (
            "Dir Benachrichtigungen senden",
            "Nur über Dinge, die du sehen darfst",
        ),
    ),
    declared(
        "acloud:platform/directory",
        (
            "Find people and groups by name",
            "For example to assign or mention them. It also sees their job titles and departments",
        ),
        (
            "Personen und Gruppen beim Namen finden",
            "Zum Beispiel um sie zuzuweisen oder zu erwähnen. Es sieht auch ihre Positionen und Abteilungen",
        ),
    ),
    declared(
        "acloud:platform/profiles",
        (
            "Change job titles and departments of people",
            "Only when an administrator does it in the app, never by itself. What single sign-on delivers stays",
        ),
        (
            "Positionen und Abteilungen von Personen ändern",
            "Nur wenn es jemand aus der Verwaltung in der App tut, nie von selbst. Was aus dem Single Sign-on kommt, bleibt",
        ),
    ),
    declared(
        "acloud:platform/assistant-tools",
        (
            "Offer tools to assistants",
            "Assistants you connect can use it for you, as far as you may yourself",
        ),
        (
            "Assistenten Werkzeuge anbieten",
            "Von dir verbundene Assistenten nutzen es für dich, nur so weit wie du selbst",
        ),
    ),
    declared(
        "acloud:platform/search",
        (
            "Show its content in the search",
            "Only to people who are allowed to see it",
        ),
        (
            "Seine Inhalte in der Suche zeigen",
            "Nur für Personen, die sie sehen dürfen",
        ),
    ),
    declared(
        "acloud:platform/live",
        ("Update open pages", "So changes appear without reloading"),
        (
            "Offene Seiten aktualisieren",
            "Damit Änderungen ohne Neuladen erscheinen",
        ),
    ),
    declared(
        "acloud:platform/blobs",
        (
            "Keep files of its own",
            "For example attachments, kept on your server",
        ),
        (
            "Eigene Dateien aufbewahren",
            "Zum Beispiel Anhänge, sie bleiben auf deinem Server",
        ),
    ),
    declared(
        "acloud:platform/mail-submission",
        (
            "Send mail in your name",
            "Through the mail server of your organisation. Answers go to your address",
        ),
        (
            "In deinem Namen E-Mails senden",
            "Über den Mailserver deiner Organisation. Antworten gehen an deine Adresse",
        ),
    ),
    declared(
        "acloud:platform/secrets",
        (
            "Keep passwords and access keys",
            "Stored encrypted. It can use them for their address and cannot read them",
        ),
        (
            "Passwörter und Zugangsschlüssel aufbewahren",
            "Verschlüsselt gespeichert. Sie kann sie für die jeweilige Adresse nutzen, aber nicht lesen",
        ),
    ),
    declared(
        "signing",
        (
            "Sign with the key \"{host}\"",
            "It can create signatures that others accept as coming from you",
        ),
        (
            "Mit dem Schlüssel „{host}“ unterschreiben",
            "Sie kann Unterschriften erstellen, die andere als deine annehmen",
        ),
    ),
    declared(
        "own-signing",
        (
            "Sign in your name with its own key \"{host}\"",
            "a.cloud makes and keeps the key, and nobody can read it. Wherever you publish its public half, the app can sign as you",
        ),
        (
            "Mit eigenem Schlüssel „{host}“ in deinem Namen unterschreiben",
            "a.cloud erzeugt und verwahrt den Schlüssel, niemand kann ihn lesen. Überall, wo du seinen öffentlichen Teil einträgst, kann die App als du unterschreiben",
        ),
    ),
    declared(
        "acloud:platform/webhooks",
        (
            "Be told by other services",
            "Gives out secret addresses on which other services report to it. If you limit the app to a network zone, those services must be inside it",
        ),
        (
            "Von anderen Diensten benachrichtigt werden",
            "Gibt geheime Adressen aus, unter denen andere Dienste ihr etwas melden. Ist die App auf eine Netzwerkzone beschränkt, müssen diese Dienste darin liegen",
        ),
    ),
    declared(
        "acloud:platform/servers",
        (
            "Connect to your own servers",
            "Only the servers an administrator has entered for it",
        ),
        (
            "Mit euren eigenen Servern verbinden",
            "Nur mit den Servern, die ein Administrator dafür eingetragen hat",
        ),
    ),
    declared(
        "acloud:platform/http-client",
        (
            "Send and fetch data over the internet",
            "Only with the addresses you allow",
        ),
        (
            "Daten über das Internet senden und holen",
            "Nur mit den Adressen, die du erlaubst",
        ),
    ),
    declared(
        "acloud:platform/files",
        (
            "Work with files you choose",
            "Only what you pick, and only with your own rights",
        ),
        (
            "Mit Dateien arbeiten, die du auswählst",
            "Nur was du auswählst und nur mit deinen eigenen Rechten",
        ),
    ),
    declared(
        "acloud:surface",
        (
            "Draw its own view",
            "It can show and change what you open in it. A browser cannot fully stop such a view from contacting other servers",
        ),
        (
            "Eine eigene Ansicht zeichnen",
            "Sie zeigt und ändert, was du darin öffnest. Ein Browser kann nicht vollständig verhindern, dass so eine Ansicht andere Server kontaktiert",
        ),
    ),
    declared(
        DEVICE_STORE_CAPABILITY,
        (
            "Keep data on the devices of people",
            "Encrypted in the browser, apart for each person, until they sign out there",
        ),
        (
            "Daten auf den Geräten der Leute behalten",
            "Verschlüsselt im Browser, für jede Person getrennt, bis sie sich dort abmeldet",
        ),
    ),
];
