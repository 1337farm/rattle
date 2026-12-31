use std::fmt;
use std::fs;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

use crate::w2_i06::OracleError;

/// macOS `sockaddr_un.sun_path` limit (104 bytes; stricter than Linux's 108).
pub const MAX_SUN_PATH_BYTES: usize = 103;

pub trait PeerCredProvider: fmt::Debug {
    fn peer_uid(&self, stream: &UnixStream) -> Result<u32, OracleError>;
}

/// Pure-`std` filesystem-ownership peer credential checker (portable across Linux & macOS).
#[derive(Debug, Clone)]
pub struct FsOwnershipAuth {
    pub socket_dir: std::path::PathBuf,
}

impl PeerCredProvider for FsOwnershipAuth {
    fn peer_uid(&self, _stream: &UnixStream) -> Result<u32, OracleError> {
        let meta = fs::symlink_metadata(&self.socket_dir).map_err(|_| OracleError::AuthUid)?;
        if !meta.file_type().is_dir() {
            return Err(OracleError::AuthUid);
        }
        if (meta.mode() & 0o077) != 0 {
            return Err(OracleError::AuthUid);
        }
        Ok(meta.uid())
    }
}

/// Deterministic peer credential provider for unit/security/spoofing tests.
#[derive(Debug, Clone, Copy)]
pub struct StaticPeerCred {
    pub uid: u32,
}

impl PeerCredProvider for StaticPeerCred {
    fn peer_uid(&self, _stream: &UnixStream) -> Result<u32, OracleError> {
        Ok(self.uid)
    }
}

pub fn validate_peer_uid<P: PeerCredProvider>(
    provider: &P,
    stream: &UnixStream,
    expected_uid: u32,
) -> Result<(), OracleError> {
    let actual = provider.peer_uid(stream)?;
    if actual != expected_uid {
        return Err(OracleError::AuthUid);
    }
    Ok(())
}

/// Creates a `0700` non-symlink directory, checks `sun_path <= 103` bytes, binds socket,
/// and enforces `0600` permissions on the bound socket.
pub fn bind_secure_socket(dir: &Path, sock_path: &Path) -> Result<UnixListener, OracleError> {
    let path_str = sock_path.to_str().ok_or(OracleError::FrameInvalid)?;
    if path_str.len() > MAX_SUN_PATH_BYTES {
        return Err(OracleError::FrameInvalid);
    }

    if dir.exists() {
        let meta = fs::symlink_metadata(dir).map_err(|_| OracleError::AuthUid)?;
        if !meta.file_type().is_dir() || (meta.mode() & 0o077) != 0 {
            return Err(OracleError::AuthUid);
        }
    } else {
        fs::DirBuilder::new()
            .mode(0o700)
            .create(dir)
            .map_err(|_| OracleError::AuthUid)?;
    }

    if sock_path.exists() {
        let _ = fs::remove_file(sock_path);
    }
    let listener = UnixListener::bind(sock_path).map_err(|_| OracleError::OracleInternal)?;
    fs::set_permissions(sock_path, fs::Permissions::from_mode(0o600))
        .map_err(|_| OracleError::AuthUid)?;

    let sock_meta = fs::symlink_metadata(sock_path).map_err(|_| OracleError::AuthUid)?;
    if (sock_meta.mode() & 0o177) != 0 {
        let _ = fs::remove_file(sock_path);
        return Err(OracleError::AuthUid);
    }
    Ok(listener)
}
