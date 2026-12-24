use super::outgoing::{ANYWHERE, LOOKUPS, SOMEWHERE};
use super::ports::PORT_CAPABILITIES;

pub const SERVICE_IDENTITY_CAPABILITY: &str = "service-identity";

pub(super) struct Capability {
    pub(super) name: &'static str,
    pub(super) english: (&'static str, &'static str),
    pub(super) german: (&'static str, &'static str),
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

pub(super) const CAPABILITIES: [Capability; 33] = [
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
            "For example to assign or mention them",
        ),
        (
            "Personen und Gruppen beim Namen finden",
            "Zum Beispiel um sie zuzuweisen oder zu erwähnen",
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
        "acloud:platform/mail",
        (
            "Read and organise your mail",
            "Sees your messages and can move and delete them",
        ),
        (
            "Deine E-Mails lesen und ordnen",
            "Sieht deine Nachrichten und kann sie verschieben und löschen",
        ),
    ),
    declared(
        "acloud:platform/mail-submission",
        (
            "Send mail as you",
            "Writes drafts and sends messages in your name",
        ),
        (
            "In deinem Namen E-Mails senden",
            "Schreibt Entwürfe und verschickt Nachrichten in deinem Namen",
        ),
    ),
    declared(
        "acloud:platform/mail-delivery",
        (
            "Change how your mail arrives",
            "Rules, absence reply and signature",
        ),
        (
            "Ändern, wie deine E-Mails ankommen",
            "Regeln, Abwesenheitsantwort und Signatur",
        ),
    ),
    declared(
        "acloud:platform/chat",
        (
            "Chat as you",
            "Reads your conversations, writes in them and manages your rooms",
        ),
        (
            "In deinem Namen chatten",
            "Liest deine Unterhaltungen, schreibt darin und verwaltet deine Räume",
        ),
    ),
    declared(
        "acloud:platform/calls",
        (
            "Start and join calls",
            "Sees who is in a call of your rooms and lets you join with camera and microphone",
        ),
        (
            "Anrufe starten und beitreten",
            "Sieht, wer in deinen Räumen telefoniert, und lässt dich mit Kamera und Mikrofon beitreten",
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
            "Sign passes with the key \"{host}\"",
            "It can create passes that the holder of this key accepts",
        ),
        (
            "Ausweise mit dem Schlüssel „{host}“ ausstellen",
            "Sie kann Ausweise erstellen, die der Besitzer dieses Schlüssels annimmt",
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
        "acloud:platform/collections",
        (
            "Work with your address books",
            "Changes and shares contacts you may change",
        ),
        (
            "Mit deinen Adressbüchern arbeiten",
            "Ändert und teilt Kontakte, die du ändern darfst",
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
];
