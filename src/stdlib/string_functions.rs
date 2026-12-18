use crate::interpreter::function::{Parameter, Sample};
use crate::interpreter::symbol::Symbol;
use crate::interpreter::{FlFunction, Scope};
use crate::list::FlList;
use crate::{FlError, Value};
use regex::Regex;
use std::sync::Arc;

/// Text is used as is (without quotes), everything else uses its normal representation.
fn to_plain_string(value: &Value) -> String {
    match value {
        Value::Text(t) => t.to_string(),
        other => other.to_string(),
    }
}

fn compile(pattern: &str) -> Result<Regex, FlError> {
    Regex::new(pattern).map_err(|e| FlError::new(format!("Invalid regular expression: {}", e)))
}

/// Convert a byte offset within `s` to a character index.
fn char_index(s: &str, byte_offset: usize) -> i64 {
    s[..byte_offset].chars().count() as i64
}

/// Convert a character index (0..=number of characters) to a byte offset.
fn byte_offset(s: &str, char_index: usize) -> usize {
    s.char_indices().nth(char_index).map_or(s.len(), |(b, _)| b)
}

fn to_index(value: i64, what: &str) -> Result<usize, FlError> {
    usize::try_from(value).map_err(|_| FlError::new(format!("negative {}: {}", what, value)))
}

fn to_char(code: i64) -> Result<char, FlError> {
    u32::try_from(code)
        .ok()
        .and_then(char::from_u32)
        .ok_or_else(|| FlError::new(format!("Not a valid character code: {}", code)))
}

fn text(s: &str) -> Value {
    Value::Text(Arc::from(s))
}

/// Register a function with one eager text parameter `string` which returns `f(string)`.
fn add_text_function(
    scope: &dyn Scope,
    name: &str,
    comment: &str,
    f: fn(&str) -> Result<Value, FlError>,
    samples: Vec<Sample>,
) {
    FlFunction::put_in_scope(
        scope,
        "strings",
        name,
        comment,
        vec![Parameter::new_from_spec("string", "A text", "ET").unwrap()],
        false,
        Box::new(move |_scope: &Arc<dyn Scope>, p: &Vec<Value>| f(&p[0].as_text()?)),
        samples,
    );
}

pub fn add_string_functions(scope: &dyn Scope) {
    FlFunction::put_in_scope(
        scope,
        "strings",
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
            Sample::new("(to-string '(+ 1 2))", "\"(+ 1 2)\""),
            Sample::new("(to-string nil)", "\"nil\""),
        ],
    );


    FlFunction::put_in_scope(
        scope,
        "strings",
        "join",
        "Evaluate all expressions, convert them to strings, join (concatenate) the strings.",
        vec![Parameter::new_from_spec("expression", "Expressions to join", "E").unwrap()],
        true,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            Ok(text(&p.iter().map(to_plain_string).collect::<String>()))
        }),
        vec![
            Sample::new("(join \"a\")", "\"a\""),
            Sample::new("(join \"a\" 1 \"b\")", "\"a1b\""),
            Sample::new("(join (+ 1 2) nil)", "\"3nil\""),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "strings",
        "join-list",
        "Join the strings within a list.",
        vec![Parameter::new_from_spec("values", "List of values", "EL").unwrap()],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let list = p[0].as_list()?;
            Ok(text(&list.into_iter().map(|v| to_plain_string(&v)).collect::<String>()))
        }),
        vec![
            Sample::new("(join-list (list))", "\"\""),
            Sample::new("(join-list (list \"a\" 1 \"b\"))", "\"a1b\""),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "strings",
        "format-number",
        "Format a number to a string. Uses the standard Rust format, with a dot as decimal \
         separator and no grouping character.",
        vec![Parameter::new_from_spec("number", "Integer or real", "EIR").unwrap()],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| match &p[0] {
            Value::Integer(i) => Ok(text(&i.to_string())),
            Value::Real(r) => Ok(text(&r.to_string())),
            other => Err(FlError::new(format!("Not a number: {:?}", other))),
        }),
        vec![
            Sample::new("(format-number 1234567)", "\"1234567\""),
            Sample::new("(format-number -42)", "\"-42\""),
            Sample::new("(format-number 1234.5)", "\"1234.5\""),
        ],
    );

    add_text_function(
        scope,
        "parse-number",
        "Parse a string to a number. Returns an integer when the text is an integer, \
         otherwise a real. A dot is the decimal separator, there is no grouping character.",
        |s| {
            if let Ok(i) = s.parse::<i64>() {
                Ok(Value::Integer(i))
            } else {
                match s.parse::<f64>() {
                    Ok(r) if r.is_finite() => Ok(Value::Real(r)),
                    _ => Err(FlError::new(format!("Not a number: \"{}\"", s))),
                }
            }
        },
        vec![
            Sample::new("(parse-number \"42\")", "42"),
            Sample::new("(parse-number \"42e1\")", "420"),
            Sample::new("(parse-number \"42e-1\")", "4.2"),
            Sample::new("(parse-number \"-42\")", "-42"),
            Sample::new("(parse-number \"1.5\")", "1.5"),
            Sample::new("(parse-number \"abc\")", "Error: Not a number: \"abc\""),
            Sample::new("(parse-number \"\")", "Error: Not a number: \"\""),
        ],
    );

    add_text_function(
        scope,
        "length",
        "Determine the length (number of characters) of a string.",
        |s| Ok(Value::Integer(s.chars().count() as i64)),
        vec![
            Sample::new("(length \"\")", "0"),
            Sample::new("(length \"abc\")", "3"),
            Sample::new("(length \"äö€\")", "3"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "strings",
        "char-at",
        "Return the code (integer) of the character at position index.",
        vec![
            Parameter::new_from_spec("string", "A text", "ET").unwrap(),
            Parameter::new_from_spec("index", "Index of the character, starting at 0", "EI")
                .unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let s = p[0].as_text()?;
            let index = to_index(p[1].as_integer()?, "index")?;
            match s.chars().nth(index) {
                Some(c) => Ok(Value::Integer(c as i64)),
                None => Err(FlError::new(format!("index >= length: {}", index))),
            }
        }),
        vec![
            Sample::new("(char-at \"abc\" 0)", "97"),
            Sample::new("(char-at \"a€\" 1)", "8364"),
            Sample::new("(char-at \"abc\" 3)", "Error: index >= length: 3"),
            Sample::new("(char-at \"abc\" -1)", "Error: negative index: -1"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "strings",
        "from-char",
        "Build a string from one character (UTF integer).",
        vec![Parameter::new_from_spec("char-as-int", "Character code", "EI").unwrap()],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            Ok(text(&to_char(p[0].as_integer()?)?.to_string()))
        }),
        vec![
            Sample::new("(from-char 97)", "\"a\""),
            Sample::new("(from-char 8364)", "\"€\""),
            Sample::new("(from-char -1)", "Error: Not a valid character code: -1"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "strings",
        "from-chars",
        "Build a string from a list of characters (UTF integers).",
        vec![Parameter::new_from_spec("list-of-chars", "List of character codes", "EL").unwrap()],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let mut result = String::new();
            for code in &p[0].as_list()? {
                result.push(to_char(code.as_integer()?)?);
            }
            Ok(text(&result))
        }),
        vec![
            Sample::new("(from-chars (list))", "\"\""),
            Sample::new("(from-chars (list 97 98 8364))", "\"ab€\""),
            Sample::new("(from-chars (list 97 -1))", "Error: Not a valid character code: -1"),
        ],
    );

    add_text_function(
        scope,
        "to-chars",
        "Build a list of UTF codes from a string.",
        |s| {
            Ok(Value::List(FlList::from_vec_values(
                s.chars().map(|c| Value::Integer(c as i64)).collect(),
            )))
        },
        vec![
            Sample::new("(to-chars \"\")", "()"),
            Sample::new("(to-chars \"ab€\")", "(97 98 8364)"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "strings",
        "index-of",
        "Determine the first index of a regex pattern in a string. Return -1 for not found.",
        vec![
            Parameter::new_from_spec("string", "A text", "ET").unwrap(),
            Parameter::new_from_spec("pattern", "Regular expression", "ET").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let s = p[0].as_text()?;
            let regex = compile(&p[1].as_text()?)?;
            Ok(Value::Integer(
                regex.find(&s).map_or(-1, |m| char_index(&s, m.start())),
            ))
        }),
        vec![
            Sample::new("(index-of \"abcabc\" \"b\")", "1"),
            Sample::new("(index-of \"abcabc\" \"[c-d]+\")", "2"),
            Sample::new("(index-of \"a€b\" \"b\")", "2"),
            Sample::new("(index-of \"abc\" \"x\")", "-1"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "strings",
        "last-index-of",
        "Determine the last index of a regex pattern in a string. Return -1 for not found.",
        vec![
            Parameter::new_from_spec("string", "A text", "ET").unwrap(),
            Parameter::new_from_spec("pattern", "Regular expression", "ET").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let s = p[0].as_text()?;
            let regex = compile(&p[1].as_text()?)?;
            Ok(Value::Integer(
                regex.find_iter(&s).last().map_or(-1, |m| char_index(&s, m.start())),
            ))
        }),
        vec![
            Sample::new("(last-index-of \"abcabc\" \"b\")", "4"),
            Sample::new("(last-index-of \"abcabc\" \"[a-b]+\")", "3"),
            Sample::new("(last-index-of \"abc\" \"x\")", "-1"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "strings",
        "substring",
        "Returns a substring starting at begin-index (including) and ending at end-index \
         (excluding).",
        vec![
            Parameter::new_from_spec("string", "A text", "ET").unwrap(),
            Parameter::new_from_spec("begin-index", "First character, starting at 0", "EI")
                .unwrap(),
            Parameter::new_from_spec("end-index", "Character after the last one", "EI").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let s = p[0].as_text()?;
            let begin = to_index(p[1].as_integer()?, "begin-index")?;
            let end = to_index(p[2].as_integer()?, "end-index")?;
            if begin > end {
                return Err(FlError::new(format!("begin-index > end-index: {} > {}", begin, end)));
            }
            if end > s.chars().count() {
                return Err(FlError::new(format!("end-index > length: {}", end)));
            }
            Ok(text(&s[byte_offset(&s, begin)..byte_offset(&s, end)]))
        }),
        vec![
            Sample::new("(substring \"abcdef\" 1 3)", "\"bc\""),
            Sample::new("(substring \"abcdef\" 0 6)", "\"abcdef\""),
            Sample::new("(substring \"a€c\" 1 2)", "\"€\""),
            Sample::new("(substring \"abc\" 2 2)", "\"\""),
            Sample::new("(substring \"abc\" 2 1)", "Error: begin-index > end-index: 2 > 1"),
            Sample::new("(substring \"abc\" 0 4)", "Error: end-index > length: 4"),
            Sample::new("(substring \"abc\" -1 2)", "Error: negative begin-index: -1"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "strings",
        "match",
        "Matches a string against a regular expression. Returns a list where the first element \
         contains the position of the match, followed by the complete match, followed by the \
         partial matches (marked by parentheses in the pattern, nil for a group which did not \
         take part in the match). Empty list if no match found.",
        vec![
            Parameter::new_from_spec("string", "A text", "ET").unwrap(),
            Parameter::new_from_spec("regex", "Regular expression", "ET").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let s = p[0].as_text()?;
            let regex = compile(&p[1].as_text()?)?;
            let Some(captures) = regex.captures(&s) else {
                return Ok(Value::List(FlList::empty()));
            };
            let mut values = vec![Value::Integer(char_index(&s, captures.get(0).unwrap().start()))];
            for group in captures.iter() {
                values.push(group.map_or(Value::Nil, |m| text(m.as_str())));
            }
            Ok(Value::List(FlList::from_vec_values(values)))
        }),
        vec![
            Sample::new("(match \"abc\" \"x\")", "()"),
            Sample::new("(match \"abcd\" \"bc\")", "(1 \"bc\")"),
            Sample::new("(match \"a=12;\" \"(\\\\w)=(\\\\d+)\")", "(0 \"a=12\" \"a\" \"12\")"),
            Sample::new("(match \"b\" \"(a)?b\")", "(0 \"b\" nil)"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "strings",
        "replace-all",
        "Replaces each substring of this string that matches the given regex with the given \
         replacement. In the replacement, $1 (or ${1}) is the first group, $$ is a dollar sign.",
        vec![
            Parameter::new_from_spec("string", "A text", "ET").unwrap(),
            Parameter::new_from_spec("regex", "Regular expression", "ET").unwrap(),
            Parameter::new_from_spec("replacement", "Replacement text", "ET").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let regex = compile(&p[1].as_text()?)?;
            Ok(text(&regex.replace_all(&p[0].as_text()?, &*p[2].as_text()?)))
        }),
        vec![
            Sample::new("(replace-all \"abcabc\" \"b\" \"X\")", "\"aXcaXc\""),
            Sample::new("(replace-all \"a1b22\" \"\\\\d+\" \"#\")", "\"a#b#\""),
            Sample::new("(replace-all \"ab\" \"(a)(b)\" \"$2$1\")", "\"ba\""),
            Sample::new("(replace-all \"abc\" \"x\" \"y\")", "\"abc\""),
        ],
    );

    add_text_function(
        scope,
        "to-lower-case",
        "Convert the string to lower case.",
        |s| Ok(text(&s.to_lowercase())),
        vec![Sample::new("(to-lower-case \"AbÄ\")", "\"abä\"")],
    );

    add_text_function(
        scope,
        "to-upper-case",
        "Convert the string to upper case.",
        |s| Ok(text(&s.to_uppercase())),
        vec![
            Sample::new("(to-upper-case \"Abä\")", "\"ABÄ\""),
            Sample::new("(to-upper-case \"Aßä\")", "\"ASSÄ\""),
            ],
    );

    add_text_function(
        scope,
        "trim",
        "Remove white space at begin and end.",
        |s| Ok(text(s.trim())),
        vec![
            Sample::new("(trim \"  a b \")", "\"a b\""),
            Sample::new("(trim \"   \")", "\"\""),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "strings",
        "split",
        "Split string by regular expression, limit number of results if limit is positive. \
         0 will return all, but omit trailing empty strings. -1 (or any negative number) will \
         return all.",
        vec![
            Parameter::new_from_spec("input-string", "A text", "ET").unwrap(),
            Parameter::new_from_spec("regex", "Regular expression", "ET").unwrap(),
            Parameter::new_from_spec("limit", "Maximum number of results", "EI").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let s = p[0].as_text()?;
            let regex = compile(&p[1].as_text()?)?;
            let limit = p[2].as_integer()?;
            let mut parts: Vec<&str> = if limit > 0 {
                regex.splitn(&s, limit as usize).collect()
            } else {
                regex.split(&s).collect()
            };
            // Like Java: no trailing empty strings for limit 0, unless nothing was split.
            if limit == 0 && parts.len() > 1 {
                while parts.last() == Some(&"") {
                    parts.pop();
                }
            }
            Ok(Value::List(FlList::from_vec_values(
                parts.into_iter().map(text).collect(),
            )))
        }),
        vec![
            Sample::new("(split \"a,b,c\" \",\" -1)", "(\"a\" \"b\" \"c\")"),
            Sample::new("(split \"a,b,c\" \",\" 2)", "(\"a\" \"b,c\")"),
            Sample::new("(split \"a,b,,\" \",\" 0)", "(\"a\" \"b\")"),
            Sample::new("(split \"a,b,,\" \",\" -1)", "(\"a\" \"b\" \"\" \"\")"),
            Sample::new("(split \"a1b22c\" \"\\\\d+\" 0)", "(\"a\" \"b\" \"c\")"),
            Sample::new("(split \"abc\" \",\" 0)", "(\"abc\")"),
            Sample::new("(split \"\" \",\" 0)", "(\"\")"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "strings",
        "symbol",
        "Create a symbol.",
        vec![Parameter::new_from_spec("string", "Name of the symbol", "ET").unwrap()],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            Ok(Value::Symbol(Symbol::new(&p[0].as_text()?, None, None)))
        }),
        vec![Sample::new("(symbol \"abc\")", "abc")],
    );

    FlFunction::put_in_scope(
        scope,
        "strings",
        "name-of-symbol",
        "Determine the name of a symbol.",
        // Not eager: an evaluated symbol would be replaced by its value. A symbol is used
        // as it is, any other expression (e.g. a call of `symbol`) is evaluated here.
        vec![Parameter::new_from_spec("symbol", "A symbol or an expression returning one", "SL").unwrap()],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let value = match &p[0] {
                Value::Symbol(_) => p[0].clone(),
                other => other.evaluate(scope)?,
            };
            match value {
                Value::Symbol(s) => Ok(text(s.name())),
                other => Err(FlError::new(format!("Not a symbol: {:?}", other))),
            }
        }),
        vec![
            Sample::new("(name-of-symbol abc)", "\"abc\""),
            Sample::new("(name-of-symbol (symbol \"q\"))", "\"q\""),
            Sample::new("(name-of-symbol (list 1))", "Error: Not a symbol: List(FlList { buckets: [Bucket { values: [Integer(1)] }] })"),
        ],
    );

/*
### serialize-to-json
Convert value to JSON string. When the value contains symbols, `true` and `false` will be converted to
JSON boolean values. All other symbols are converted to JSON strings.
```
(serialize-to-json value)
```

### parse-json
Convert a JSON string to list/object.
`true` and `false` are converted to 1 and 0.
```
(parse-json string)
```
*/
}
