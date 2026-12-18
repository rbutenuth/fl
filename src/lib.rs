use std::{error::Error, fmt, sync::Arc};

pub mod interpreter;
pub mod list;
pub mod parser;
pub mod stdlib;

pub use interpreter::value::{Value, ValueType, ValueTypes};
pub use parser::Position;

#[derive(Debug, Clone)]
pub struct FlError {
    message: String,
    /// Application defined error id, 0 when not set.
    id: i64,
    position: Arc<Position>,
    /// The underlying cause. `Arc` keeps `FlError` cloneable.
    cause: Option<Arc<FlError>>,
}

/// Two errors are equal when their messages and ids are equal. Cause and position are
/// ignored (`dyn Error` has no `PartialEq`).
impl PartialEq for FlError {
    fn eq(&self, other: &Self) -> bool {
        self.message == other.message && self.id == other.id
    }
}

impl fmt::Display for FlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: ", self.position)?;
        write!(f, "{}", self.message)
    }
}

impl Error for FlError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.cause.as_deref().map(|e| e as &(dyn Error + 'static))
    }
}

impl FlError {
    /// Accepts `&str` (one allocation) or `String` (moved in, no copy).
    pub fn new(message: impl Into<String>) -> FlError {
        Self::new_with_id(message, 0)
    }

    /// Creates an error with an application defined id.
    pub fn new_with_id(message: impl Into<String>, id: i64) -> FlError {
        FlError {
            message: message.into(),
            id,
            cause: None,
            position: Arc::new(Position::unknown()),
        }
    }

    /// Creates an error with an underlying cause, available via `Error::source()`.
    pub fn with_cause(
        message: impl Into<String>,
        cause: FlError,
    ) -> FlError {
        Self::with_cause_and_id(message, cause, 0)
    }

    /// Creates an error with an underlying cause and an application defined id.
    pub fn with_cause_and_id(
        message: impl Into<String>,
        cause: FlError,
        id: i64,
    ) -> FlError {
        FlError {
            message: message.into(),
            id,
            cause: Some(Arc::new(cause)),
            position: Arc::new(Position::unknown()),
        }
    }

    /// Sets the source position (builder style). `None` leaves the error without position.
    pub fn with_position(mut self, position: Position) -> FlError {
        self.position = Arc::new(position);
        self
    }

    /// The error message, without position.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The error id, 0 if none was given.
    pub fn id(&self) -> i64 {
        self.id
    }

    /// The source position where the error happened, if known.
    pub fn position(&self) -> Arc<Position> {
        self.position.clone()
    }

    pub fn cause(&self) -> Option<&FlError> {
        self.cause.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<FlError>();
    }

    #[test]
    fn id_defaults_to_zero_and_is_kept_by_clone_and_position() {
        assert_eq!(0, FlError::new("x").id());
        let err = FlError::new_with_id("x", 42).with_position(Position::anonymous(1, 1));
        assert_eq!(42, err.id());
        assert_eq!(42, err.clone().id());
        assert_eq!(0, FlError::with_cause("x", FlError::new("c")).id());
        let with_cause = FlError::with_cause_and_id("x", FlError::new("c"), 7);
        assert_eq!(7, with_cause.id());
        assert!(with_cause.source().is_some());
        // The id takes part in equality, position does not.
        assert_ne!(err, FlError::new("x"));
        assert_eq!(err, FlError::new_with_id("x", 42));
    }

    #[test]
    fn display_includes_position_as_prefix() {
        let err = FlError::new("boom");
        assert_eq!("<unknown>:0:0: boom", err.to_string());
        let err = err.with_position(Position::anonymous(3, 7));
        assert_eq!("<anonymous>:3:7: boom", err.to_string());
    }

    #[test]
    fn source_is_none_by_default() {
        assert!(FlError::new("x").source().is_none());
    }

    #[test]
    fn source_is_chained() {
        let cause = FlError::new("cause");
        let err = FlError::with_cause("outer", cause.clone());
        let source = err.source().expect("source expected");
        assert_eq!(source.to_string(), cause.to_string());
        assert!(source.source().is_none());
        // Clone keeps the cause, equality only looks at the message.
        assert!(err.clone().source().is_some());
        assert_eq!(err, FlError::new("outer"));
    }
}
