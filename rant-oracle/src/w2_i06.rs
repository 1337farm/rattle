use std::fmt;
use std::io;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    ErrVersion,
    ErrFrameInvalid,
    ErrJsonInvalid,
    ErrAuthUid,
    ErrReplayNonce,
    ErrHashMismatch,
    ErrTimeout,
    ErrOracleInternal,
    ErrReceiptInvalid,
}

impl ErrorCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ErrVersion => "ERR_VERSION",
            Self::ErrFrameInvalid => "ERR_FRAME_INVALID",
            Self::ErrJsonInvalid => "ERR_JSON_INVALID",
            Self::ErrAuthUid => "ERR_AUTH_UID",
            Self::ErrReplayNonce => "ERR_REPLAY_NONCE",
            Self::ErrHashMismatch => "ERR_HASH_MISMATCH",
            Self::ErrTimeout => "ERR_TIMEOUT",
            Self::ErrOracleInternal => "ERR_ORACLE_INTERNAL",
            Self::ErrReceiptInvalid => "ERR_RECEIPT_INVALID",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "ERR_VERSION" => Some(Self::ErrVersion),
            "ERR_FRAME_INVALID" => Some(Self::ErrFrameInvalid),
            "ERR_JSON_INVALID" => Some(Self::ErrJsonInvalid),
            "ERR_AUTH_UID" => Some(Self::ErrAuthUid),
            "ERR_REPLAY_NONCE" => Some(Self::ErrReplayNonce),
            "ERR_HASH_MISMATCH" => Some(Self::ErrHashMismatch),
            "ERR_TIMEOUT" => Some(Self::ErrTimeout),
            "ERR_ORACLE_INTERNAL" => Some(Self::ErrOracleInternal),
            "ERR_RECEIPT_INVALID" => Some(Self::ErrReceiptInvalid),
            _ => None,
        }
    }
}

/// Exact 7-code fail-closed exit table (`TECHNICAL_CONTRACTS.md` §2.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ExitCode {
    OkAdmitted = 0,
    ExitRejected = 1,
    ExitFraming = 2,
    ExitAuthFailed = 3,
    ExitReplayOrHash = 4,
    ExitTimeout = 5,
    ExitOracleError = 6,
}

impl ExitCode {
    #[inline]
    pub const fn code(self) -> i32 {
        self as u8 as i32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OracleError {
    Rejected,
    VersionUnsupported,
    FrameInvalid,
    JsonInvalid,
    AuthUid,
    BinaryHashMismatch,
    ReplayNonce,
    HashMismatch,
    ReceiptInvalid,
    Timeout,
    TransientIo,
    OracleInternal,
    InvalidConfig,
}

impl OracleError {
    pub const fn exit_code(self) -> ExitCode {
        match self {
            Self::Rejected => ExitCode::ExitRejected,
            Self::VersionUnsupported | Self::FrameInvalid | Self::JsonInvalid => {
                ExitCode::ExitFraming
            }
            Self::AuthUid | Self::BinaryHashMismatch => ExitCode::ExitAuthFailed,
            Self::ReplayNonce | Self::HashMismatch | Self::ReceiptInvalid => {
                ExitCode::ExitReplayOrHash
            }
            Self::Timeout => ExitCode::ExitTimeout,
            Self::TransientIo | Self::OracleInternal | Self::InvalidConfig => {
                ExitCode::ExitOracleError
            }
        }
    }

    pub const fn error_code(self) -> ErrorCode {
        match self {
            Self::VersionUnsupported => ErrorCode::ErrVersion,
            Self::FrameInvalid => ErrorCode::ErrFrameInvalid,
            Self::JsonInvalid => ErrorCode::ErrJsonInvalid,
            Self::AuthUid | Self::BinaryHashMismatch => ErrorCode::ErrAuthUid,
            Self::ReplayNonce => ErrorCode::ErrReplayNonce,
            Self::HashMismatch => ErrorCode::ErrHashMismatch,
            Self::ReceiptInvalid => ErrorCode::ErrReceiptInvalid,
            Self::Timeout => ErrorCode::ErrTimeout,
            Self::Rejected | Self::TransientIo | Self::OracleInternal | Self::InvalidConfig => {
                ErrorCode::ErrOracleInternal
            }
        }
    }

    pub fn from_io(err: io::Error) -> Self {
        match err.kind() {
            io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted => Self::TransientIo,
            io::ErrorKind::TimedOut => Self::Timeout,
            _ => Self::OracleInternal,
        }
    }
}

impl fmt::Display for OracleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}(exit={})",
            self.error_code().as_str(),
            self.exit_code().code()
        )
    }
}

impl std::error::Error for OracleError {}
