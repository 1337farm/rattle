//! W3-I21: Crate specification metadata for programmatic documentation checks.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrateSpec {
    pub crate_name: &'static str,
    pub pure_std: bool,
    pub forbid_unsafe: bool,
    pub fips_180_4_sha256: bool,
    pub alignment_bytes: usize,
}

pub const CRATE_SPEC: CrateSpec = CrateSpec {
    crate_name: "antt-appendvec",
    pure_std: true,
    forbid_unsafe: true,
    fips_180_4_sha256: true,
    alignment_bytes: 128,
};
