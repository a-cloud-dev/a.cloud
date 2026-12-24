use crate::support::ocs_xml::escape;

pub const IMAPS_PORT: u16 = 993;
pub const SUBMISSIONS_PORT: u16 = 465;

pub struct Discovery<'a> {
    pub domain: &'a str,
    pub product: &'a str,
    pub mail_host: &'a str,
    pub dav_url: &'a str,
    pub help_url: &'a str,
}

fn element(out: &mut String, name: &str, text: &str) {
    out.push('<');
    out.push_str(name);
    out.push('>');
    escape(out, text);
    out.push_str("</");
    out.push_str(name);
    out.push('>');
}

fn mail_server(out: &mut String, tag: &str, kind: &str, host: &str, port: u16) {
    out.push_str(&format!("<{tag} type=\"{kind}\">"));
    element(out, "hostname", host);
    element(out, "port", &port.to_string());
    element(out, "socketType", "SSL");
    element(out, "authentication", "password-cleartext");
    element(out, "username", "%EMAILADDRESS%");
    out.push_str(&format!("</{tag}>"));
}

pub fn thunderbird(found: &Discovery<'_>) -> String {
    let mut out =
        String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<clientConfig version=\"1.1\">");
    out.push_str("<emailProvider id=\"");
    escape(&mut out, found.domain);
    out.push_str("\">");
    element(&mut out, "domain", found.domain);
    element(&mut out, "displayName", found.product);
    element(&mut out, "displayShortName", found.product);
    mail_server(
        &mut out,
        "incomingServer",
        "imap",
        found.mail_host,
        IMAPS_PORT,
    );
    mail_server(
        &mut out,
        "outgoingServer",
        "smtp",
        found.mail_host,
        SUBMISSIONS_PORT,
    );
    out.push_str("<documentation url=\"");
    escape(&mut out, found.help_url);
    out.push_str("\"><descr lang=\"en\">Sign in with an app password from your account's security page.</descr></documentation>");
    out.push_str("</emailProvider>");
    out.push_str("<addressBook type=\"carddav\">");
    element(&mut out, "username", "%EMAILADDRESS%");
    element(&mut out, "authentication", "http-basic");
    element(&mut out, "serverURL", found.dav_url);
    out.push_str("</addressBook>");
    out.push_str("</clientConfig>\n");
    out
}

fn outlook_protocol(out: &mut String, kind: &str, host: &str, port: u16, login: &str) {
    out.push_str("<Protocol>");
    element(out, "Type", kind);
    element(out, "Server", host);
    element(out, "Port", &port.to_string());
    element(out, "DomainRequired", "off");
    element(out, "LoginName", login);
    element(out, "SPA", "off");
    element(out, "SSL", "on");
    element(out, "AuthRequired", "on");
    out.push_str("</Protocol>");
}

pub fn outlook(found: &Discovery<'_>, address: &str) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<Autodiscover xmlns=\"http://schemas.microsoft.com/exchange/autodiscover/responseschema/2006\"><Response xmlns=\"http://schemas.microsoft.com/exchange/autodiscover/outlook/responseschema/2006a\"><Account>",
    );
    element(&mut out, "AccountType", "email");
    element(&mut out, "Action", "settings");
    outlook_protocol(&mut out, "IMAP", found.mail_host, IMAPS_PORT, address);
    outlook_protocol(&mut out, "SMTP", found.mail_host, SUBMISSIONS_PORT, address);
    out.push_str("</Account></Response></Autodiscover>\n");
    out
}

pub fn requested_address(body: &[u8]) -> Option<String> {
    let mut reader = quick_xml::Reader::from_reader(body);
    let mut buffer = Vec::new();
    let mut inside = false;
    loop {
        match reader.read_event_into(&mut buffer).ok()? {
            quick_xml::events::Event::Start(start) => {
                inside = start
                    .local_name()
                    .into_inner()
                    .eq_ignore_ascii_case("EMailAddress");
            }
            quick_xml::events::Event::Text(text) if inside => {
                return Some(text.xml10_content().trim().to_owned());
            }
            quick_xml::events::Event::End(_) => inside = false,
            quick_xml::events::Event::Eof => return None,
            _ => {}
        }
        buffer.clear();
    }
}

pub fn domain_of_host<'a>(host: &'a str, prefix: &str) -> &'a str {
    let host = host.split(':').next().unwrap_or(host);
    host.strip_prefix(prefix).unwrap_or(host)
}

#[cfg(test)]
mod tests {
    use super::{Discovery, domain_of_host, outlook, requested_address, thunderbird};

    const FOUND: Discovery<'static> = Discovery {
        domain: "example.de",
        product: "a.cloud & co",
        mail_host: "mail.example.de",
        dav_url: "https://cloud.example.de/remote.php/dav/",
        help_url: "https://cloud.example.de/account/security",
    };

    #[test]
    fn thunderbird_gets_the_encrypted_ports_the_address_as_login_and_the_dav_url() {
        let xml = thunderbird(&FOUND);
        assert!(xml.contains("<incomingServer type=\"imap\"><hostname>mail.example.de</hostname><port>993</port><socketType>SSL</socketType>"));
        assert!(xml.contains("<outgoingServer type=\"smtp\"><hostname>mail.example.de</hostname><port>465</port><socketType>SSL</socketType>"));
        assert!(xml.contains("<username>%EMAILADDRESS%</username>"));
        assert!(xml.contains("<addressBook type=\"carddav\"><username>%EMAILADDRESS%</username><authentication>http-basic</authentication><serverURL>https://cloud.example.de/remote.php/dav/</serverURL></addressBook>"));
        assert!(xml.contains("<displayName>a.cloud &amp; co</displayName>"));
    }

    #[test]
    fn outlook_gets_imap_and_smtp_over_ssl_with_the_address_as_login() {
        let xml = outlook(&FOUND, "henry@example.de");
        assert!(xml.contains("<Type>IMAP</Type><Server>mail.example.de</Server><Port>993</Port>"));
        assert!(xml.contains("<Type>SMTP</Type><Server>mail.example.de</Server><Port>465</Port>"));
        assert!(xml.contains("<LoginName>henry@example.de</LoginName>"));
    }

    #[test]
    fn the_address_is_read_from_an_outlook_request() {
        let body = br#"<?xml version="1.0" encoding="utf-8"?><Autodiscover xmlns="http://schemas.microsoft.com/exchange/autodiscover/outlook/requestschema/2006"><Request><EMailAddress> henry@example.de </EMailAddress><AcceptableResponseSchema>http://schemas.microsoft.com/exchange/autodiscover/outlook/responseschema/2006a</AcceptableResponseSchema></Request></Autodiscover>"#;
        assert_eq!(requested_address(body).as_deref(), Some("henry@example.de"));
        assert_eq!(requested_address(b"<Request></Request>"), None);
        assert_eq!(requested_address(b"not xml <<"), None);
    }

    #[test]
    fn the_domain_comes_from_the_host_without_its_prefix_and_port() {
        assert_eq!(
            domain_of_host("autoconfig.example.de", "autoconfig."),
            "example.de"
        );
        assert_eq!(
            domain_of_host("example.de:443", "autoconfig."),
            "example.de"
        );
    }
}
