//! Canonical target triples, `HostFacts` capability vectors, and `VerificationTier`.

use crate::error::{Error, Result};
use crate::json_codec::Json;
use crate::sha256::sha256_hex;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetTriple {
    X86_64Linux,
    Wasm32UnknownUnknown,
    Wasm32Wasip1,
    Wasm64UnknownUnknown,
}

impl TargetTriple {
    pub fn parse(raw: &str) -> Result<Self> {
        match raw.trim() {
            "x86_64-linux" => Ok(Self::X86_64Linux),
            "wasm32-unknown-unknown" => Ok(Self::Wasm32UnknownUnknown),
            "wasm32-wasip1" => Ok(Self::Wasm32Wasip1),
            "wasm64-unknown-unknown" => Ok(Self::Wasm64UnknownUnknown),
            "wasm" => Err(Error::Config(
                "bare target `wasm` is forbidden; use a canonical triple (`wasm32-unknown-unknown`, `wasm32-wasip1`, or `wasm64-unknown-unknown`)"
                    .to_string(),
            )),
            other => Err(Error::Config(format!(
                "unsupported target triple `{other}` (expected `x86_64-linux`, `wasm32-unknown-unknown`, `wasm32-wasip1`, or `wasm64-unknown-unknown`)"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::X86_64Linux => "x86_64-linux",
            Self::Wasm32UnknownUnknown => "wasm32-unknown-unknown",
            Self::Wasm32Wasip1 => "wasm32-wasip1",
            Self::Wasm64UnknownUnknown => "wasm64-unknown-unknown",
        }
    }

    pub fn is_wasm(self) -> bool {
        !matches!(self, Self::X86_64Linux)
    }

    pub fn is_64bit(self) -> bool {
        matches!(self, Self::X86_64Linux | Self::Wasm64UnknownUnknown)
    }

    pub fn default_host_facts(self) -> HostFacts {
        match self {
            Self::X86_64Linux => HostFacts {
                target_triple: self,
                has_64bit_pointers: true,
                supports_mapping: true,
                supports_threads: true,
                supports_syscalls: true,
            },
            Self::Wasm32UnknownUnknown => HostFacts {
                target_triple: self,
                has_64bit_pointers: false,
                supports_mapping: false,
                supports_threads: false,
                supports_syscalls: false,
            },
            Self::Wasm32Wasip1 => HostFacts {
                target_triple: self,
                has_64bit_pointers: false,
                supports_mapping: false,
                supports_threads: false,
                supports_syscalls: true,
            },
            Self::Wasm64UnknownUnknown => HostFacts {
                target_triple: self,
                has_64bit_pointers: true,
                supports_mapping: false,
                supports_threads: false,
                supports_syscalls: false,
            },
        }
    }
}

/// Capabilities modeled after `Linking/HostFacts.antt` (Facts 2–6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostFacts {
    pub target_triple: TargetTriple,
    /// Fact 2: `Has64BitPointers`
    pub has_64bit_pointers: bool,
    /// Fact 4: `SupportsMapping`
    pub supports_mapping: bool,
    /// Fact 5: `SupportsThreads`
    pub supports_threads: bool,
    /// Fact 6: `SupportsSystemCalls`
    pub supports_syscalls: bool,
}

impl HostFacts {
    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert(
            "target_triple".to_string(),
            Json::Str(self.target_triple.as_str().to_string()),
        );
        map.insert(
            "has_64bit_pointers".to_string(),
            Json::Bool(self.has_64bit_pointers),
        );
        map.insert(
            "supports_mapping".to_string(),
            Json::Bool(self.supports_mapping),
        );
        map.insert(
            "supports_threads".to_string(),
            Json::Bool(self.supports_threads),
        );
        map.insert(
            "supports_syscalls".to_string(),
            Json::Bool(self.supports_syscalls),
        );
        Json::Obj(map)
    }

    pub fn canonical_sha256(&self) -> String {
        sha256_hex(self.to_json().to_json_string().as_bytes())
    }

    /// Pre-flight check before codegen/proving.
    /// Enforces both crate capability requirements and the target-triple capability poset.
    pub fn validate_requirements(&self, required: &HostFactRequirements) -> Result<()> {
        if self.target_triple.is_64bit() && !self.has_64bit_pointers {
            return Err(Error::Policy(format!(
                "contradictory HostFacts: 64-bit target `{}` cannot have `has_64bit_pointers = false`",
                self.target_triple.as_str()
            )));
        }
        if !self.target_triple.is_64bit() && self.has_64bit_pointers {
            return Err(Error::Policy(format!(
                "contradictory HostFacts: 32-bit target `{}` cannot have `has_64bit_pointers = true`",
                self.target_triple.as_str()
            )));
        }
        if self.target_triple.is_wasm() && self.supports_mapping {
            return Err(Error::Policy(format!(
                "contradictory HostFacts: wasm target `{}` cannot have `supports_mapping = true`",
                self.target_triple.as_str()
            )));
        }
        if self.target_triple.is_wasm() && self.supports_threads {
            return Err(Error::Policy(format!(
                "contradictory HostFacts: wasm target `{}` cannot have `supports_threads = true`",
                self.target_triple.as_str()
            )));
        }
        if matches!(
            self.target_triple,
            TargetTriple::Wasm32UnknownUnknown | TargetTriple::Wasm64UnknownUnknown
        ) && self.supports_syscalls
        {
            return Err(Error::Policy(format!(
                "contradictory HostFacts: freestanding target `{}` cannot have `supports_syscalls = true`",
                self.target_triple.as_str()
            )));
        }
        if required.requires_64bit_pointers && !self.has_64bit_pointers {
            return Err(Error::Policy(format!(
                "target `{}` violates HostFacts Fact 2 (`Has64BitPointers` is false)",
                self.target_triple.as_str()
            )));
        }
        if required.requires_mapping && !self.supports_mapping {
            return Err(Error::Policy(format!(
                "target `{}` violates HostFacts Fact 4 (`SupportsMapping` is false)",
                self.target_triple.as_str()
            )));
        }
        if required.requires_threads && !self.supports_threads {
            return Err(Error::Policy(format!(
                "target `{}` violates HostFacts Fact 5 (`SupportsThreads` is false)",
                self.target_triple.as_str()
            )));
        }
        if required.requires_syscalls && !self.supports_syscalls {
            return Err(Error::Policy(format!(
                "target `{}` violates HostFacts Fact 6 (`SupportsSystemCalls` is false)",
                self.target_triple.as_str()
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostFactRequirements {
    pub requires_64bit_pointers: bool,
    pub requires_mapping: bool,
    pub requires_threads: bool,
    pub requires_syscalls: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerificationTier {
    VerifiedE2e,
    VerifiedWasmRefinement,
    VerifiedMirOnly,
    Unproved,
}

impl VerificationTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VerifiedE2e => "verified-e2e",
            Self::VerifiedWasmRefinement => "verified-wasm-refinement",
            Self::VerifiedMirOnly => "verified-mir-only",
            Self::Unproved => "unproved",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "verified-e2e" => Ok(Self::VerifiedE2e),
            "verified-wasm-refinement" => Ok(Self::VerifiedWasmRefinement),
            "verified-mir-only" => Ok(Self::VerifiedMirOnly),
            "unproved" => Ok(Self::Unproved),
            other => Err(Error::Policy(format!(
                "unknown verification_tier `{other}`"
            ))),
        }
    }

    pub fn is_proved(self) -> bool {
        !matches!(self, Self::Unproved)
    }

    /// Explicit monotone verification strength rank (higher = stronger guarantee).
    pub fn rank(self) -> u8 {
        match self {
            Self::Unproved => 0,
            Self::VerifiedMirOnly => 1,
            Self::VerifiedWasmRefinement => 2,
            Self::VerifiedE2e => 3,
        }
    }

    pub fn is_at_least(self, required: Self) -> bool {
        self.rank() >= required.rank()
    }

    pub fn weakest(a: Self, b: Self) -> Self {
        if a.rank() <= b.rank() {
            a
        } else {
            b
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bare_wasm_and_64bit_on_wasm32() {
        assert!(TargetTriple::parse("wasm").is_err());
        let w32 = TargetTriple::Wasm32UnknownUnknown.default_host_facts();
        assert!(w32
            .validate_requirements(&HostFactRequirements {
                requires_64bit_pointers: true,
                ..HostFactRequirements::default()
            })
            .is_err());
        let w64 = TargetTriple::Wasm64UnknownUnknown.default_host_facts();
        assert!(w64
            .validate_requirements(&HostFactRequirements {
                requires_64bit_pointers: true,
                ..HostFactRequirements::default()
            })
            .is_ok());
    }
}
