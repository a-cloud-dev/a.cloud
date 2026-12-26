pub const VERSION: &str = "35.0.4.1";
pub const VERSION_STRING: &str = "35.0.4";
pub const MAJOR: u32 = 35;
pub const MINOR: u32 = 0;
pub const MICRO: u32 = 4;

pub const SPACE_UNKNOWN: i64 = -2;
pub const SPACE_UNLIMITED: i64 = -3;
pub const CHECKSUM_TYPES: [&str; 2] = ["SHA1", "ADLER32"];
pub const PREFERRED_CHECKSUM: &str = "SHA1";

pub fn status(product_name: &str) -> serde_json::Value {
    serde_json::json!({
        "installed": true,
        "maintenance": false,
        "needsDbUpgrade": false,
        "version": VERSION,
        "versionstring": VERSION_STRING,
        "edition": "",
        "productname": product_name,
        "extendedSupport": false,
    })
}
