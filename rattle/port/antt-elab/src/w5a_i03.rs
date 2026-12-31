//! Trusted-admission containment, prefix isolation, and round-trip verification (`WP-5a`, Verifier Invariant 3).

/// Item admitted from a cached artifact into a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmittedItem {
    pub qualified_name: String,
    pub bodyless: bool,
    pub digest: u64,
}

/// Admission error enforcing module prefix isolation, hole/axiom parity, and round-trip checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmissionError {
    PrefixViolation { module: String, item: String },
    BodylessMismatch { item: String },
    RoundTripMismatch { item: String },
}

/// Session-owned ledger of trusted admitted items.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustLedger {
    pub took_on_trust: Vec<String>,
}

impl TrustLedger {
    /// Admit an item for `module` enforcing `"{module}."` prefix isolation, exact `holes`/`axioms`
    /// bodyless matching, and `read_back_with` round-trip verification, recording it in `took_on_trust`.
    pub fn admit_item<F>(
        &mut self,
        module: &str,
        item: &AdmittedItem,
        expected_bodyless: bool,
        read_back_with: F,
    ) -> Result<(), AdmissionError>
    where
        F: FnOnce(&str) -> Option<u64>,
    {
        let required_prefix = format!("{module}.");
        if !item.qualified_name.starts_with(&required_prefix) {
            return Err(AdmissionError::PrefixViolation {
                module: module.to_string(),
                item: item.qualified_name.clone(),
            });
        }
        if item.bodyless != expected_bodyless {
            return Err(AdmissionError::BodylessMismatch {
                item: item.qualified_name.clone(),
            });
        }
        match read_back_with(&item.qualified_name) {
            Some(rt_digest) if rt_digest == item.digest => {
                self.took_on_trust.push(item.qualified_name.clone());
                Ok(())
            }
            _ => Err(AdmissionError::RoundTripMismatch {
                item: item.qualified_name.clone(),
            }),
        }
    }
}
