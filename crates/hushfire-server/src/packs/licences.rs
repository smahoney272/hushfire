//! The licences packs installed here can have ([ADR 0100](../../../../docs/adr/0100-installing-packs.md)).

use std::collections::BTreeSet;
use std::sync::Arc;

use hushfire_board::check::Licence;

/// Those accepted if the instance file doesn't say: common ones that let anyone share the work and use it
/// commercially, as `CONTENT_POLICY.md` asks of this repository.
const USUAL: [&str; 11] = [
    "0BSD",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "CC-BY-3.0",
    "CC-BY-4.0",
    "CC-BY-SA-3.0",
    "CC-BY-SA-4.0",
    "CC0-1.0",
    "MIT",
    "OFL-1.1",
];

/// Something in the list that isn't one licence.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` isn't the SPDX identifier of a licence, such as `CC-BY-4.0`")]
pub struct NotALicence(String);

/// The licences accepted, by SPDX identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Licences(Arc<BTreeSet<String>>);

impl Default for Licences {
    fn default() -> Self {
        Self(Arc::new(USUAL.map(str::to_owned).into()))
    }
}

impl Licences {
    /// These licences and no others.
    ///
    /// # Errors
    ///
    /// Returns [`NotALicence`] for one that isn't an SPDX identifier.
    pub fn new(ids: &[String]) -> Result<Self, NotALicence> {
        for id in ids {
            // An identifier is met by accepting it alone, unlike `MIT OR Apache-2.0`.
            let alone = BTreeSet::from([id.clone()]);
            if !Licence::try_from(id.clone()).is_ok_and(|one| one.is_met_by(&alone)) {
                return Err(NotALicence(id.clone()));
            }
        }
        Ok(Self(Arc::new(ids.iter().cloned().collect())))
    }

    /// Their identifiers.
    #[must_use]
    pub fn ids(&self) -> &BTreeSet<String> {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_single_licences_can_be_listed() {
        let of = |id: &str| Licences::new(&[id.to_owned()]);
        assert_eq!(of("CC-BY-NC-4.0").unwrap().ids().len(), 1);
        for bad in ["", "MIT OR Apache-2.0", "my own"] {
            assert_eq!(of(bad), Err(NotALicence(bad.to_owned())));
        }
        let usual: Vec<String> = Licences::default().ids().iter().cloned().collect();
        assert_eq!(Licences::new(&usual), Ok(Licences::default()));
    }
}
