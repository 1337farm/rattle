use crate::w2_i06::OracleError;

pub const PROTOCOL_VERSION: u32 = 1;

pub fn check_protocol_version(version: u32) -> Result<(), OracleError> {
    if version != PROTOCOL_VERSION {
        return Err(OracleError::VersionUnsupported);
    }
    Ok(())
}
