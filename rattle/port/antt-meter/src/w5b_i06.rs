use std::fmt;

/// Portable system memory probe trait (Linux `/proc` vs macOS/fallback `NullProbe`).
pub trait SysProbe: fmt::Debug {
    fn resident_bytes(&self) -> Option<u64>;
    fn mem_available_bytes(&self) -> Option<u64>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct NullProbe;

impl SysProbe for NullProbe {
    fn resident_bytes(&self) -> Option<u64> {
        None
    }

    fn mem_available_bytes(&self) -> Option<u64> {
        None
    }
}

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, Copy, Default)]
pub struct LinuxProcProbe;

#[cfg(target_os = "linux")]
impl SysProbe for LinuxProcProbe {
    fn resident_bytes(&self) -> Option<u64> {
        let bytes = std::fs::read("/proc/self/status").ok()?;
        crate::w5b_i01::kib_after(&bytes, b"VmRSS:")
    }

    fn mem_available_bytes(&self) -> Option<u64> {
        let bytes = std::fs::read("/proc/meminfo").ok()?;
        crate::w5b_i01::kib_after(&bytes, b"MemAvailable:")
    }
}

#[cfg(target_os = "linux")]
pub fn default_probe() -> LinuxProcProbe {
    LinuxProcProbe
}

#[cfg(not(target_os = "linux"))]
pub fn default_probe() -> NullProbe {
    NullProbe
}
