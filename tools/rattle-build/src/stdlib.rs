//! Exact `rattle/library/*/BUILD.bazel` dependency graph at `3237c1496`.

use crate::target::TargetTriple;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StdLibSpec {
    pub name: &'static str,
    pub deps: &'static [&'static str],
    pub uses_core: bool,
    pub sliced: bool,
    pub large: bool,
    pub const_eval: bool,
    pub needs_type_depth: Option<u64>,
    pub unproved: &'static [&'static str],
    pub os_coupled: bool,
}

impl StdLibSpec {
    /// Returns explicit + implicit (`uses_core`) dependencies in deterministic order.
    pub fn effective_deps(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.uses_core && !self.deps.contains(&"core") {
            out.push("core");
        }
        for &d in self.deps {
            if !out.contains(&d) {
                out.push(d);
            }
        }
        out.sort();
        out
    }

    pub fn supports_target(&self, triple: TargetTriple) -> bool {
        if self.os_coupled {
            matches!(triple, TargetTriple::X86_64Linux)
        } else {
            true
        }
    }
}

pub const STD_LIBRARIES: &[StdLibSpec] = &[
    // OS-independent (wasm-eligible) tier
    StdLibSpec {
        name: "core",
        deps: &[],
        uses_core: false,
        sliced: true,
        large: true,
        const_eval: false,
        needs_type_depth: Some(2),
        unproved: &[
            "any-outline-unproved",
            "mem-unproved",
            "object-unproved",
            "slice-disjoint-unproved",
        ],
        os_coupled: false,
    },
    StdLibSpec {
        name: "global",
        deps: &[],
        uses_core: true,
        sliced: true,
        large: false,
        const_eval: false,
        needs_type_depth: None,
        unproved: &[],
        os_coupled: false,
    },
    StdLibSpec {
        name: "arena",
        deps: &[],
        uses_core: true,
        sliced: false,
        large: false,
        const_eval: false,
        needs_type_depth: Some(1),
        unproved: &[],
        os_coupled: false,
    },
    StdLibSpec {
        name: "bump",
        deps: &[],
        uses_core: true,
        sliced: false,
        large: false,
        const_eval: false,
        needs_type_depth: Some(2),
        unproved: &[],
        os_coupled: false,
    },
    StdLibSpec {
        name: "alloc",
        deps: &["global"],
        uses_core: true,
        sliced: true,
        large: false,
        const_eval: true,
        needs_type_depth: Some(6),
        unproved: &["alloc-unproved", "object-unproved", "vec-unproved"],
        os_coupled: false,
    },
    // Linux/OS-coupled tier (blocked on bare wasm32)
    StdLibSpec {
        name: "os",
        deps: &[],
        uses_core: true,
        sliced: true,
        large: false,
        const_eval: false,
        needs_type_depth: Some(1),
        unproved: &[],
        os_coupled: true,
    },
    StdLibSpec {
        name: "access",
        deps: &["os"],
        uses_core: true,
        sliced: true,
        large: false,
        const_eval: false,
        needs_type_depth: Some(0),
        unproved: &[],
        os_coupled: true,
    },
    StdLibSpec {
        name: "heap",
        deps: &["access", "os"],
        uses_core: true,
        sliced: true,
        large: false,
        const_eval: true,
        needs_type_depth: Some(4),
        unproved: &[],
        os_coupled: true,
    },
    StdLibSpec {
        name: "std",
        deps: &["access", "alloc", "global", "heap", "os"],
        uses_core: true,
        sliced: true,
        large: true,
        const_eval: true,
        needs_type_depth: Some(9),
        unproved: &[
            "error-unproved",
            "object-unproved",
            "rc-object-counts-unproved",
            "string-unproved",
            "sync-arc-object-counts-unproved",
        ],
        os_coupled: true,
    },
];

pub fn lookup_stdlib(name: &str) -> Option<&'static StdLibSpec> {
    STD_LIBRARIES.iter().find(|s| s.name == name)
}

pub fn os_independent_tier() -> Vec<&'static StdLibSpec> {
    STD_LIBRARIES.iter().filter(|s| !s.os_coupled).collect()
}

pub fn full_linux_tier() -> Vec<&'static StdLibSpec> {
    STD_LIBRARIES.iter().collect()
}

/// Fail-closed check forbidding OS-coupled stdlib crates (`os`, `access`, `heap`, `std`)
/// as either the current crate or a direct dependency on targets that do not support them.
pub fn validate_stdlib_for_target(
    crate_name: &str,
    dependencies: &std::collections::BTreeMap<String, String>,
    target: TargetTriple,
) -> crate::error::Result<()> {
    if let Some(spec) = lookup_stdlib(crate_name) {
        if spec.os_coupled && !spec.supports_target(target) {
            return Err(crate::error::Error::Policy(format!(
                "OS-coupled stdlib crate `{}` is forbidden on target `{}`",
                spec.name,
                target.as_str()
            )));
        }
    }
    for dep_name in dependencies.keys() {
        if let Some(spec) = lookup_stdlib(dep_name) {
            if spec.os_coupled && !spec.supports_target(target) {
                return Err(crate::error::Error::Policy(format!(
                    "crate `{crate_name}` depends on OS-coupled stdlib crate `{}` which is forbidden on target `{}`",
                    spec.name,
                    target.as_str()
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_exact_upstream_library_attributes() {
        let core = lookup_stdlib("core").expect("core");
        assert!(!core.uses_core);
        assert_eq!(core.effective_deps(), Vec::<&str>::new());
        assert_eq!(core.unproved.len(), 4);
        assert_eq!(core.needs_type_depth, Some(2));

        let alloc = lookup_stdlib("alloc").expect("alloc");
        assert_eq!(alloc.effective_deps(), vec!["core", "global"]);
        assert_eq!(alloc.needs_type_depth, Some(6));
        assert_eq!(alloc.unproved.len(), 3);

        let std_lib = lookup_stdlib("std").expect("std");
        assert_eq!(
            std_lib.effective_deps(),
            vec!["access", "alloc", "core", "global", "heap", "os"]
        );
        assert_eq!(std_lib.needs_type_depth, Some(9));
        assert_eq!(std_lib.unproved.len(), 5);
        assert!(!std_lib.supports_target(TargetTriple::Wasm32UnknownUnknown));
        assert!(std_lib.supports_target(TargetTriple::X86_64Linux));
    }
}
