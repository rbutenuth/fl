use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use std::{fs, process, sync::Arc};

use clap::Parser as ClapParser;
use fl::FlError;
use fl::interpreter::Engine;
use fl::Position;
use fl::parser::Parser;

/// The fl interpreter: evaluates all expressions of the given files, one file after the other.
#[derive(ClapParser, Debug)]
#[command(version, about)]
struct Cli {
    /// Source files to run
    #[arg(value_name = "FILE")]
    files: Vec<String>,
}

/// Prints the chain of errors, root cause first and the outermost error last.
fn print_stacktrace(error: &FlError) {
    let mut entries = vec![error];
    let mut current = error.cause();
    while let Some(cause) = current {
        entries.push(cause);
        current = cause.cause();
    }
    entries.reverse();
    for entry in entries {
        println!("  {}", entry);
    }
}

/// Builds a `'static` iterator yielding `io::Result<char>` from stdin
fn stdin_chars() -> impl Iterator<Item = io::Result<char>> {
    // io::stdin() implements BufRead directly without .lock(),
    // allowing the returned iterator to satisfy `'static`.
    io::stdin().lines().flat_map(|line_res| match line_res {
        Ok(mut line) => {
            line.push('\n');
            let chars: Vec<_> = line.chars().map(Ok).collect();
            chars.into_iter()
        }
        Err(e) => vec![Err(e)].into_iter(),
    })
}

/// Evaluates all expressions delivered by the parser and prints the result of each one.
/// The first error is printed as stacktrace and stops the evaluation.
fn evaluate_all(engine: &Engine, parser: Parser) {
    for value_or_err in parser {
        match value_or_err {
            Ok(value) => match engine.evaluate(value) {
                Ok(result) => println!("{}", result),
                Err(e) => {
                    print_stacktrace(&e);
                    break;
                }
            },
            Err(e) => {
                print_stacktrace(&e);
                break;
            }
        }
    }
}

/// Reads, parses and evaluates the files one after the other, printing the result of each
/// expression. An error in a file stops the evaluation of that file, the next file is still
/// processed. A file which can't be read terminates the program.
fn handle_files(engine: &Engine, files: &[String]) {
    for file in files {
        let content = match fs::read_to_string(file) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("error reading {}: {}", file, e);
                process::exit(1);
            }
        };
        evaluate_all(engine, Parser::parser_from_string_with_source(file, &content));
    }
}

/// Reads, parses and evaluates the code from stdin. A read error terminates the program.
fn handle_stdin(engine: &Engine) {
    // The parser needs plain chars: stop at the first read error and remember it.
    let read_error: Rc<RefCell<Option<io::Error>>> = Rc::new(RefCell::new(None));
    let error_slot = Rc::clone(&read_error);
    let chars = stdin_chars().map_while(move |result| match result {
        Ok(ch) => Some(ch),
        Err(e) => {
            *error_slot.borrow_mut() = Some(e);
            None
        }
    });
    let start = Position::new(Arc::new(String::from("<stdin>")), Arc::new(String::new()), 1, 1);
    evaluate_all(engine, Parser::parser_from_iterator(start, Box::new(chars)));
    if let Some(e) = read_error.take() {
        eprintln!("error reading stdin: {}", e);
        process::exit(1);
    }
}

fn main() {
    let files = Cli::parse().files;

    let engine = Engine::new();
    let _scope = Arc::clone(&engine.scope);

    if files.is_empty() {
        handle_stdin(&engine);
    } else {
        handle_files(&engine, &files);
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    //use fl::interpreter::function::x;

    #[test]
    fn create() {
        let _engine = Engine::new();
    }

    #[test]
    fn cli_takes_one_or_more_files() {
        let cli = Cli::try_parse_from(["fl", "a.fl", "b.fl"]).unwrap();
        assert_eq!(vec!["a.fl", "b.fl"], cli.files);
    }

    #[test]
    fn cli_accepts_no_file() {
        let cli = Cli::try_parse_from(["fl"]).unwrap();
        assert!(cli.files.is_empty());
    }
}
