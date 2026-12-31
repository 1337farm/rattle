#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessSysContract {
    pub pure_std_forbid_unsafe: bool,
    pub explicit_capability_deltas: bool,
}

pub const fn process_sys_contract() -> ProcessSysContract {
    ProcessSysContract {
        pure_std_forbid_unsafe: true,
        explicit_capability_deltas: true,
    }
}
