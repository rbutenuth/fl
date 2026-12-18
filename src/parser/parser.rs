use std::sync::Arc;

use crate::interpreter::Symbol;
use crate::parser::Position;
use crate::{
    FlError, Value,
    list::FlList,
    parser::{
        scanner::Scanner,
        token::{Token, Type::*},
    },
};

pub struct Parser {
    scanner: Scanner,
    next_token: Option<Token>,
}

impl Iterator for Parser {
    type Item = Result<Value, FlError>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.next_token.take() {
            None => None,
            Some(token) => Some(self.value(token)),
        }
    }
}

impl Parser {
    pub fn from_scanner(mut scanner: Scanner) -> Parser {
        let t = scanner.next();
        Parser {
            scanner: scanner,
            next_token: t,
        }
    }

    pub fn value(&mut self, token: Token) -> Result<Value, FlError> {
        let position = token.position;
        match token.t_type {
            TLeftParen => self.list(position),
            TQuote => self.quote(position),
            TTrue => Ok(self.boolean(true)),
            TFalse => Ok(self.boolean(false)),
            TInteger { value } => Ok(self.integer(value)),
            TReal { value } => Ok(self.real(value)),
            TSymbol { value, comment } => Ok(self.symbol(value, comment, Some(position))),
            TText { value } => Ok(self.text(value)),
            NonScanable { message } => Err(FlError::new(&*message).with_position(position)),
            _ => Err(FlError::new("unexpected )").with_position(position)),
        }
    }

    pub fn parser_from_string(content: &str) -> Parser {
        Parser::from_scanner(Scanner::from_string(content))
    }

    pub fn parser_from_string_with_source(
        name: impl Into<String>,
        content: impl Into<String>,
    ) -> Parser {
        let chars: Vec<char> = content.into().chars().collect();
        Parser::parser_from_iterator(
            Position::new(Arc::new(name.into()), Arc::new(String::new()), 1, 1),
            Box::new(chars.into_iter()),
        )
    }

    /// Parse the characters delivered by `chars`, which may be read lazily (e.g. from a
    /// stream). `position` is the position of the first character.
    pub fn parser_from_iterator(
        position: Position,
        chars: Box<dyn Iterator<Item = char>>,
    ) -> Parser {
        Parser::from_scanner(Scanner::from_named_source(position, chars))
    }

    fn integer(&mut self, i: i64) -> Value {
        self.fetch_next_token();
        Value::Integer(i)
    }

    fn real(&mut self, f: f64) -> Value {
        self.fetch_next_token();
        Value::Real(f)
    }

    fn symbol(
        &mut self,
        symbol: Arc<str>,
        comment: Option<Arc<str>>,
        position: Option<Position>,
    ) -> Value {
        self.fetch_next_token();
        Value::Symbol(Symbol::new(&symbol, comment.as_deref(), position))
    }

    fn boolean(&mut self, value: bool) -> Value {
        self.fetch_next_token();
        Value::Boolean(value)
    }

    fn text(&mut self, text: Arc<str>) -> Value {
        self.fetch_next_token();
        Value::Text(Arc::from(text))
    }

    fn list(&mut self, start: Position) -> Result<Value, FlError> {
        self.fetch_next_token(); // skip (

        let mut elements: Vec<Value> = Vec::new();

        loop {
            match &self.next_token {
                None => {
                    // Report the position of the unclosed (
                    return Err(
                        FlError::new("Unexpected end of source in list").with_position(start)
                    );
                }
                Some(token) if matches!(token.t_type, TRightParen) => break,
                Some(_) => {
                    let token = self.next_token.take().unwrap();
                    elements.push(self.value(token)?);
                }
            }
        }

        self.fetch_next_token(); // skip )
        Ok(Value::List(FlList::from_vec_values(elements)))
    }

    fn quote(&mut self, position: Position) -> Result<Value, FlError> {
        self.fetch_next_token(); // skip '
        let symbol = Value::Symbol(Symbol::new("quote", None, Some(position)));
        let token = self.next_token.take().unwrap();
        let value = self.value(token)?;
        Ok(Value::List(FlList::from_pair(symbol, value)))
    }

    fn fetch_next_token(&mut self) {
        self.next_token = self.scanner.next();
    }
}

#[cfg(test)]
mod tests {
    use crate::interpreter::Symbol;
    use crate::list::tests::*;
    use crate::parser::Position;
    use crate::parser::parser::Parser;
    use crate::{FlError, Value};
    use std::sync::Arc;

    #[test]
    fn test_empty_source() {
        let mut p = Parser::parser_from_string("");
        let next = p.next();
        assert!(next.is_none());
    }

    #[test]
    fn test_integer_constant() {
        let mut p = Parser::parser_from_string("42");
        assert_eq!(Value::Integer(42), p.next().unwrap().unwrap());
    }

    #[test]
    fn test_parser_from_iterator() {
        let chars = "(1 2)\n  foo".to_string().chars().collect::<Vec<char>>().into_iter();
        let mut p = Parser::parser_from_iterator(Position::anonymous_start(), Box::new(chars));
        assert_eq!("(1 2)", p.next().unwrap().unwrap().to_string());
        match p.next().unwrap().unwrap() {
            Value::Symbol(s) => {
                assert_eq!("foo", s.name());
                assert_eq!(Some(&Position::anonymous(2, 3)), s.position());
            }
            other => panic!("expected a symbol, got {}", other),
        }
        assert!(p.next().is_none());
    }

    #[test]
    fn test_parser_from_iterator_uses_start_position() {
        let start = Position::new(Arc::new("src".to_string()), Arc::new(String::new()), 5, 7);
        let mut p = Parser::parser_from_iterator(start.clone(), Box::new("x".chars()));
        match p.next().unwrap().unwrap() {
            Value::Symbol(s) => assert_eq!(Some(&start), s.position()),
            other => panic!("expected a symbol, got {}", other),
        }
    }

    #[test]
    fn test_boolean_constants() {
        let mut p = Parser::parser_from_string("true false (true false) 1");
        assert_eq!(Value::Boolean(true), p.next().unwrap().unwrap());
        assert_eq!(Value::Boolean(false), p.next().unwrap().unwrap());
        assert_eq!("(true false)", p.next().unwrap().unwrap().to_string());
        assert_eq!(Value::Integer(1), p.next().unwrap().unwrap());
        assert!(p.next().is_none());
    }

    #[test]
    fn test_real_constant() {
        let mut p = Parser::parser_from_string("3.14");
        assert_eq!(Value::Real(3.14), p.next().unwrap().unwrap());
    }

    #[test]
    fn test_text_constant() {
        let mut p = Parser::parser_from_string("\"a text\"");
        assert_eq!(Value::Text(Arc::from("a text")), p.next().unwrap().unwrap());
    }

    #[test]
    fn test_symbol_with_comment() {
        let mut p = Parser::parser_from_string("; bla fasel\nfoo");
        let symbol = p.next().unwrap().unwrap();
        // Comment is not considered for equality of symbols
        assert_eq!(Value::Symbol(Symbol::new("foo", None, None)), symbol);
        match symbol {
            Value::Symbol(s) => {
                assert_eq!("foo", s.name());
                assert_eq!(Some("bla fasel"), s.comment());
            }
            _ => panic!("symbol expected"),
        }
    }

    // Value::Symbol(Symbol::new(symbol, comment))

    #[test]
    fn test_unexpected_right_paren() {
        let mut p = Parser::parser_from_string(")");
        assert_eq!(Err(FlError::new("unexpected )")), p.next().unwrap());
    }

    #[test]
    fn test_error_has_position() {
        let mut p = Parser::parser_from_string("  )");
        let err = p.next().unwrap().unwrap_err();
        let pos = err.position();
        assert_eq!((1, 3), (pos.line(), pos.column()));
    }

    #[test]
    fn test_unclosed_list_reports_position_of_open_paren() {
        let mut p = Parser::parser_from_string("1\n  (2 3");
        assert!(p.next().unwrap().is_ok());
        let err = p.next().unwrap().unwrap_err();
        let pos = err.position();
        assert_eq!((2, 3), (pos.line(), pos.column()));
    }

    #[test]
    fn test_empty_list() {
        let mut p = Parser::parser_from_string("()");
        let value = p.next().unwrap();
        match value {
            Ok(Value::List(list)) => assert_eq!(0, list.len()),
            _ => panic!("list expected"),
        }
    }

    #[test]
    fn test_list_of_integers() {
        let mut p = Parser::parser_from_string("(1 2 3)");
        let value = p.next().unwrap();
        match value {
            Ok(Value::List(list)) => verify(&list, 1, 4),
            _ => panic!("list expected"),
        }
    }
}
