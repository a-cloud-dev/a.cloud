use std::collections::BTreeSet;

#[derive(Debug, Clone, Default)]
pub struct HostInterfaces(BTreeSet<String>);

impl HostInterfaces {
    pub fn has(&self, interface: &str) -> bool {
        self.0.contains(interface)
    }
}

impl FromIterator<String> for HostInterfaces {
    fn from_iter<T: IntoIterator<Item = String>>(names: T) -> Self {
        Self(names.into_iter().collect())
    }
}
