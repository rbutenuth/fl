use std::{fmt::{Display, Formatter, Result}, sync::Arc};
use super::position::Position;

#[derive(Debug, PartialEq)]
pub enum Type {
    TLeftParen,
    TRightParen,
    TQuote,
    TTrue,
    TFalse,
    TInteger {
        value: i64,
    },
    TReal {
        value: f64,
    },
    TSymbol {
        value: Arc<str>,
        comment: Option<Arc<str>>
    },
    TText {
        value: Arc<str>,
    },
    NonScanable {
        message: Arc<str>,
    },
}

impl Display for Type {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::TLeftParen => write!(f, "("),
            Self::TRightParen => write!(f, ")"),
            Self::TQuote => write!(f, "'"),
            Self::TTrue => write!(f, "true"),
            Self::TFalse => write!(f, "false"),
            Self::TInteger { value } => write!(f, "{}", value),
            Self::TReal { value } => write!(f, "{}", value),
            Self::TSymbol{ value, comment} => match comment {
                Some(c) => write!(f, "\n; {}\n{}", c, value),
                None => write!(f, "{}", value),
            },
            Self::TText { value } => write!(f, "\"{}\"", value),
            Self::NonScanable { message } => write!(f, "{}", message),
        }
    }
}

pub struct Token {
    pub t_type: Type,
    pub position: Position,
}

impl Token {
    pub fn new(t_type: Type) -> Self {
        Self {
            t_type: t_type,
            position: Position::anonymous_start(),
        }
    }

    pub fn new_with_pos(t_type: Type, position: Position) -> Self {
        Self {
            t_type: t_type,
            position: position,
        }
    }

    pub fn new_error(message: &str, position: Position) -> Self {
        Self {
            t_type: Type::NonScanable { message: Arc::from(message) },
            position: position,
        }
    }
}

impl Display for Token {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "{}", self.t_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_primitives() {
        assert_eq!(Type::TLeftParen.to_string(), "(");
        assert_eq!(Type::TRightParen.to_string(), ")");
        assert_eq!(Type::TQuote.to_string(), "'");
    }

    #[test]
    fn test_integer64() {
        let t = Type::TInteger { value: 42 };
        assert_eq!(t.to_string(), "42");
    }

    #[test]
    fn test_real() {
        let t = Type::TReal { value: 3.14 };
        assert_eq!(t.to_string(), "3.14");
    }

    #[test]
    fn test_symbol() {
        let t = Type::TSymbol {
            value: Arc::from("i-am-a-symbol"),
            comment: None,
        };
        assert_eq!(t.to_string(), "i-am-a-symbol");
    }

    #[test]
    fn test_symbol_with_comment() {
        let t = Type::TSymbol {
            value: Arc::from("i-am-a-symbol"),
            comment: Some(Arc::from("I come with a comment!")),
        };
        assert_eq!(t.to_string(), "\n; I come with a comment!\ni-am-a-symbol");
    }

    #[test]
    fn test_text() {
        let t = Type::TText {
            value: Arc::from("i-am-a-string"),
        };
        assert_eq!(t.to_string(), "\"i-am-a-string\"");
    }

    #[test]
    fn test_error() {
        let t = Type::NonScanable {
            message: Arc::from("this is bad!"),
        };
        assert_eq!(t.to_string(), "this is bad!");
    }

    #[test]
    fn test_equal_type() {
        let t1 = Type::TInteger { value: 1 };
        let t2 = Type::TInteger { value: 1 };
        assert_eq!(t1, t2);
    }

    #[test]
    fn test_token_without_position() {
        let t = Token::new(Type::TInteger { value: 42 });
        assert_eq!(Type::TInteger { value: 42 }, t.t_type);
    }

    #[test]
    fn test_token_with_position() {
        let file = Arc::new(String::from("file.fpl"));
        let pos = Position::new(file.clone(), Arc::new(String::new()),1, 10);
        let t = Token::new_with_pos(Type::TInteger { value: 42 }, pos);
        assert_eq!(Type::TInteger { value: 42 }, t.t_type);
        let pos2 = t.position;
        assert_eq!(pos2.line(), 1);
        assert_eq!(pos2.column(), 10);
        assert_eq!(pos2.source(), file);
        assert_eq!(pos2.to_string(), "file.fpl:1:10")
    }
}
