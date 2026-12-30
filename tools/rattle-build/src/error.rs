use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Invalid CLI flag, manifest, lockfile, or config input.
    Config(String),
    /// Pre-flight soundness or policy gate rejected the build.
    Policy(String),
    /// A `rattle` compiler/prover step exited non-zero or failed proof verification.
    RattleStepFailed {
        step: String,
        exit_code: Option<i32>,
        stderr: String,
    },
    /// A configured target plugin exited non-zero or emitted an invalid receipt.
    PluginFailed(String),
    /// Symlink detected in a real-directory-only path.
    SymlinkRejected(String),
    /// CAS entry integrity check failed (safe to quarantine/evict).
    Integrity(String),
    /// Local filesystem / OS error (MUST NOT mark healthy CAS entries damaged).
    LocalIo(String),
    /// Lockfile verification failed.
    LockMismatch(String),
}

impl Error {
    pub fn is_cas_poisonable(&self) -> bool {
        matches!(self, Self::Integrity(_))
    }

    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Config(_) => 2,
            Self::Policy(_) => 3,
            Self::RattleStepFailed { .. } => 4,
            Self::PluginFailed(_) => 5,
            Self::SymlinkRejected(_) => 6,
            Self::Integrity(_) => 7,
            Self::LocalIo(_) => 8,
            Self::LockMismatch(_) => 9,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(m) => write!(f, "config error: {m}"),
            Self::Policy(m) => write!(f, "policy error: {m}"),
            Self::RattleStepFailed {
                step,
                exit_code,
                stderr,
            } => write!(
                f,
                "rattle step `{step}` failed (exit {exit_code:?}): {}",
                stderr.trim()
            ),
            Self::PluginFailed(m) => write!(f, "plugin failed: {m}"),
            Self::SymlinkRejected(m) => write!(f, "symlink rejected: {m}"),
            Self::Integrity(m) => write!(f, "integrity error: {m}"),
            Self::LocalIo(m) => write!(f, "local I/O error: {m}"),
            Self::LockMismatch(m) => write!(f, "lock mismatch: {m}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::LocalIo(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
