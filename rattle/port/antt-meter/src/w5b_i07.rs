use crate::w5b_i06::{NullProbe, SysProbe};

#[derive(Debug, Clone, Copy)]
pub struct MockProbe {
    pub rss: Option<u64>,
    pub avail: Option<u64>,
}

impl SysProbe for MockProbe {
    fn resident_bytes(&self) -> Option<u64> {
        self.rss
    }

    fn mem_available_bytes(&self) -> Option<u64> {
        self.avail
    }
}

pub fn run_probe_unit_suite() -> bool {
    let null = NullProbe;
    if null.resident_bytes().is_some() || null.mem_available_bytes().is_some() {
        return false;
    }
    let mock = MockProbe {
        rss: Some(64 * 1024 * 1024),
        avail: Some(1024 * 1024 * 1024),
    };
    mock.resident_bytes() == Some(64 * 1024 * 1024)
        && mock.mem_available_bytes() == Some(1024 * 1024 * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_portable_sys_probe() {
        assert!(run_probe_unit_suite());
    }
}
