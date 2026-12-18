use std::{
    fmt::{Display, Formatter, Result},
    sync::Arc,
};

#[derive(Clone, PartialEq, Debug)]
pub struct Position {
    source: Arc<String>,
    function: Arc<String>,
    line: usize,
    column: usize,
}

impl Position {
    pub fn new(source: Arc<String>, function: Arc<String>, line: usize, column: usize) -> Self {
        Position {
            source: source,
            function,
            line,
            column,
        }
    }

    pub fn anonymous_start() -> Self {
        Position {
            source: Arc::new(String::from("<anonymous>")),
            function: Arc::new(String::new()),
            line: 1,
            column: 1,
        }
    }

    pub fn anonymous(line: usize, column: usize) -> Self {
        Position {
            source: Arc::new(String::from("<anonymous>")),
            function: Arc::new(String::new()),
            line,
            column,
        }
    }

    pub fn unknown() -> Self {
        Position {
            source: Arc::new(String::from("<unknown>")),
            function: Arc::new(String::new()),
            line: 0,
            column: 0,
        }
    }

    pub fn get_source(&self) -> Arc<String> {
        self.source.clone()
    }

    pub fn get_line(&self) -> usize {
        self.line
    }

    pub fn get_column(&self) -> usize {
        self.column
    }

    pub fn next_column(&mut self) {
        self.column += 1
    }

    pub fn start_of_line(&mut self) {
        self.column = 1
    }

    pub fn start_of_next_line(&mut self) {
        self.line += 1;
        self.column = 1
    }
}

impl Display for Position {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "{}:{}:{}", self.source, self.line, self.column)
    }
}
