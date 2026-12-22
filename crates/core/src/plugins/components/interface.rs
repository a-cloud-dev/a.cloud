use semver::Version;

const MAX_INTERFACE: usize = 180;

pub(super) struct Interface {
    pub(super) name: String,
    pub(super) version: Version,
}

impl Interface {
    pub(super) fn parse(id: &str) -> Option<Self> {
        if id.len() > MAX_INTERFACE {
            return None;
        }
        let (name, version) = id.split_once('@')?;
        let (package, interface) = name.split_once('/')?;
        let (namespace, package) = package.split_once(':')?;
        let is_named = [namespace, package, interface].iter().all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        });
        if !is_named {
            return None;
        }
        Some(Self {
            name: name.to_owned(),
            version: Version::parse(version).ok()?,
        })
    }

    pub(super) fn is_satisfied_by(&self, export: &Self) -> bool {
        let (wanted, offered) = (&self.version, &export.version);
        if self.name != export.name || wanted.major != offered.major {
            return false;
        }
        if !wanted.pre.is_empty() || !offered.pre.is_empty() {
            return (wanted.minor, wanted.patch, &wanted.pre)
                == (offered.minor, offered.patch, &offered.pre);
        }
        if wanted.major == 0 && wanted.minor != offered.minor {
            return false;
        }
        if wanted.major == 0 && wanted.minor == 0 && wanted.patch != offered.patch {
            return false;
        }
        (offered.minor, offered.patch) >= (wanted.minor, wanted.patch)
    }
}
