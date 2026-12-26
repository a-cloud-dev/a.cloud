const ENCRYPTED: &str = "inbound";
const PLAIN: &str = "inbound-plain";
pub const PORT_CAPABILITIES: [&str; 2] = [ENCRYPTED, PLAIN];

pub const fn port_capability(is_always_encrypted: bool) -> &'static str {
    if is_always_encrypted {
        ENCRYPTED
    } else {
        PLAIN
    }
}

pub fn is_port_capability(capability: &str) -> bool {
    PORT_CAPABILITIES.contains(&capability)
}

pub fn taken_back_with<'a>(capability: &'a &'a str) -> &'a [&'a str] {
    if is_port_capability(capability) {
        &PORT_CAPABILITIES
    } else {
        std::slice::from_ref(capability)
    }
}
