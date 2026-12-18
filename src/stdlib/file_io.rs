use crate::interpreter::function::{Parameter, Sample};
use crate::interpreter::{Engine, FlFunction, Scope};
use crate::list::FlList;
use crate::parser::Parser;
use crate::{FlError, Value};
use std::fs;
use std::sync::Arc;

/// Parse all expressions in `content`. When `evaluate` is true, each expression is
/// evaluated in `scope` and its result is used instead. Returns a list of the values.
fn parse_content(
    source: &str,
    content: &str,
    evaluate: bool,
    scope: &Arc<dyn Scope>,
) -> Result<Value, FlError> {
    let mut values = Vec::new();
    for value in Parser::parser_from_string_with_source(source, content) {
        let value = value?;
        values.push(if evaluate {
            value.evaluate(scope)?
        } else {
            value
        });
    }
    Ok(Value::List(FlList::from_vec_values(values)))
}

pub fn add_file_io_functions(scope: &dyn Scope) {
    FlFunction::put_in_scope(
        scope,
        "file-io",
        "parse-string",
        "Parse (and evaluate if parameter evaluate is true) all expressions within the string. \
         Return a list which contains the results.",
        vec![
            Parameter::new_from_spec("string", "Text to parse", "ET").unwrap(),
            Parameter::new_from_spec("evaluate", "Evaluate the expressions when true", "E")
                .unwrap(),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let evaluate = Engine::evaluate_to_boolean(&p[1], scope)?;
            parse_content("<string>", &p[0].as_text()?, evaluate, scope)
        }),
        vec![
            Sample::new("(parse-string \"\" 0)", "()"),
            Sample::new("(parse-string \"1 (+ 1 2) x\" 0)", "(1 (+ 1 2) x)"),
            Sample::new("(parse-string \"1 (+ 1 2)\" 1)", "(1 3)"),
            Sample::new("(parse-string \"(/ 1 0)\" 0)", "((/ 1 0))"),
            Sample::new("(parse-string \"(/ 1 0)\" 1)", "Error: division by 0"),
            Sample::new(
                "(parse-string \"(1 2\" 0)",
                "Error: Unexpected end of source in list",
            ),
            Sample::new(
                "(parse-string 1 0)",
                "Error: Variable string expects Text, but got Integer",
            ),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "file-io",
        "parse-file",
        "Parse (and evaluate if parameter evaluate is true) all expressions within the file. \
         Return a list which contains the results. The file must be UTF-8 encoded.",
        vec![
            Parameter::new_from_spec("file", "Name of the file to parse", "ET").unwrap(),
            Parameter::new_from_spec("evaluate", "Evaluate the expressions when true", "E")
                .unwrap(),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let evaluate = Engine::evaluate_to_boolean(&p[1], scope)?;
            let name = p[0].as_text()?;
            let content = fs::read_to_string(&*name)
                .map_err(|e| FlError::new(format!("Can't read file {}: {}", name, e)))?;
            parse_content(&name, &content, evaluate, scope)
        }),
        vec![
            Sample::new(
                "(sequential \
                   (write-string-to-file \"/tmp/fl-parse-file-1.fl\" \"1 (+ 1 2)\") \
                   (parse-file \"/tmp/fl-parse-file-1.fl\" 0))",
                "(1 (+ 1 2))",
            ),
            Sample::new(
                "(sequential \
                   (write-string-to-file \"/tmp/fl-parse-file-2.fl\" \"1 (+ 1 2)\") \
                   (parse-file \"/tmp/fl-parse-file-2.fl\" 1))",
                "(1 3)",
            ),
            Sample::new(
                "(sequential \
                   (write-string-to-file \"/tmp/fl-parse-file-3.fl\" \"(/ 1 0)\") \
                   (parse-file \"/tmp/fl-parse-file-3.fl\" 1))",
                "Error: division by 0",
            ),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "file-io",
        "to-string",
        "Converts an expression into its string representation.",
        vec![Parameter::new_from_spec("expression", "Expression to convert", "E").unwrap()],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            Ok(Value::Text(Arc::from(p[0].to_string())))
        }),
        vec![
            Sample::new("(to-string 42)", "\"42\""),
            Sample::new("(to-string (+ 1 2))", "\"3\""),
            Sample::new("(to-string nil)", "\"nil\""),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "file-io",
        "write-string-to-file",
        "Write the content of a string to a file. Use UTF-8 as encoding. Return nil.",
        vec![
            Parameter::new_from_spec("filename", "Name of the file", "ET").unwrap(),
            Parameter::new_from_spec("content", "Text to write", "ET").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let name = p[0].as_text()?;
            fs::write(&*name, p[1].as_text()?.as_bytes())
                .map_err(|e| FlError::new(format!("Can't write file {}: {}", name, e)))?;
            Ok(Value::Nil)
        }),
        vec![
            Sample::new(
                "(write-string-to-file \"/tmp/fl-write-1.txt\" \"hello\")",
                "nil",
            ),
            Sample::new(
                "(sequential \
                   (write-string-to-file \"/tmp/fl-write-2.txt\" \"first\") \
                   (write-string-to-file \"/tmp/fl-write-2.txt\" \"second\") \
                   (read-string-from-file \"/tmp/fl-write-2.txt\"))",
                "\"second\"",
            ),
            Sample::new(
                "(write-string-to-file \"/tmp/fl-no-such-directory/x.txt\" \"a\")",
                "Error: Can't write file /tmp/fl-no-such-directory/x.txt: \
                 No such file or directory (os error 2)",
            ),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "file-io",
        "read-string-from-file",
        "Read the content from file. The file must be UTF-8 encoded.",
        vec![Parameter::new_from_spec("name", "Name of the file", "ET").unwrap()],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let name = p[0].as_text()?;
            let content = fs::read_to_string(&*name)
                .map_err(|e| FlError::new(format!("Can't read file {}: {}", name, e)))?;
            Ok(Value::Text(Arc::from(content)))
        }),
        vec![
            Sample::new(
                "(sequential \
                   (write-string-to-file \"/tmp/fl-read-1.txt\" \"hello\") \
                   (read-string-from-file \"/tmp/fl-read-1.txt\"))",
                "\"hello\"",
            ),
            Sample::new(
                "(sequential \
                   (write-string-to-file \"/tmp/fl-read-2.txt\" \"\") \
                   (read-string-from-file \"/tmp/fl-read-2.txt\"))",
                "\"\"",
            ),
            Sample::new(
                "(read-string-from-file \"/tmp/fl-does-not-exist.txt\")",
                "Error: Can't read file /tmp/fl-does-not-exist.txt: \
                 No such file or directory (os error 2)",
            ),
        ],
    );
}
