use thiserror::Error;

/// Errors produced by scage itself.
#[derive(Debug, Error)]
pub enum ScageError {
    #[error("command is required after `--` (or as the first positional argument)")]
    MissingCommand,

    #[error("user namespaces are unavailable on this kernel (unshare(CLONE_NEWUSER) failed: {0})")]
    UserNamespaceUnavailable(String),

    #[error("failed to write {map}: {source}")]
    IdMap {
        map: &'static str,
        #[source]
        source: std::io::Error,
    },

    #[error("landlock ruleset error: {0}")]
    Landlock(String),

    #[error("unknown profile `{0}` in {1}")]
    UnknownProfile(String, std::path::PathBuf),

    #[error("invalid --profile value: {0}")]
    InvalidProfile(String),
}

pub type ScageResult<T> = std::result::Result<T, ScageError>;
