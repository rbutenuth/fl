use std::{fs, process, sync::Arc};

use clap::Parser as ClapParser;
use fl::FlError;
use fl::interpreter::Engine;
use fl::parser::Parser;

/// The fl interpreter: evaluates all expressions of the given files, one file after the other.
#[derive(ClapParser, Debug)]
#[command(version, about)]
struct Cli {
    /// Source files to run
    #[arg(required = true, value_name = "FILE")]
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

fn main() {
    let files = Cli::parse().files;

    let engine = Engine::new();
    let _scope = Arc::clone(&engine.scope);

    for file in &files {
        let content = match fs::read_to_string(file) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("error reading {}: {}", file, e);
                process::exit(1);
            }
        };
        for value_or_err in Parser::parser_from_string_with_source(file, &content) {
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
    fn cli_requires_a_file() {
        assert!(Cli::try_parse_from(["fl"]).is_err());
    }
}
