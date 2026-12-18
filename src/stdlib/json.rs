use crate::interpreter::function::{Parameter, Sample};
use crate::interpreter::scope::MapScope;
use crate::interpreter::{FlFunction, Scope};
use crate::list::FlList;
use crate::{FlError, Value, ValueTypes};
use serde_json::{Map, Number, Value as Json};
use std::sync::Arc;

fn from_json(json: Json) -> Result<Value, FlError> {
    Ok(match json {
        Json::Null => Value::Nil,
        Json::Bool(b) => Value::Boolean(b),
        Json::Number(n) => match n.as_i64() {
            Some(i) => Value::Integer(i),
            // Floating point, or an integer which does not fit into an i64.
            None => Value::Real(n.as_f64().unwrap_or(f64::NAN)),
        },
        Json::String(s) => Value::Text(Arc::from(s)),
        Json::Array(items) => Value::List(FlList::from_vec_values(
            items.into_iter().map(from_json).collect::<Result<Vec<_>, _>>()?,
        )),
        Json::Object(members) => {
            let dict = MapScope::new(None);
            for (key, value) in members {
                dict.define(&key, ValueTypes::ALL, from_json(value)?)?;
            }
            Value::Dict(Arc::new(dict))
        }
    })
}

fn to_json(value: &Value) -> Result<Json, FlError> {
    Ok(match value {
        Value::Nil => Json::Null,
        Value::Boolean(b) => Json::Bool(*b),
        Value::Integer(i) => Json::Number(Number::from(*i)),
        Value::Real(r) => Json::Number(
            Number::from_f64(*r)
                .ok_or_else(|| FlError::new(format!("Can't convert {} to JSON", r)))?,
        ),
        Value::Text(t) => Json::String(t.to_string()),
        Value::List(list) => Json::Array(
            list.into_iter().map(|v| to_json(&v)).collect::<Result<Vec<_>, _>>()?,
        ),
        Value::Dict(dict) => {
            // Only the dict itself, not the parents. Entries are sorted by key.
            let mut members = Map::new();
            for entry in dict.entries() {
                members.insert(entry.key, to_json(&entry.value)?);
            }
            Json::Object(members)
        }
        Value::Lazy(lazy) => to_json(&lazy.evaluate()?)?,
        Value::Symbol(_) | Value::Function(_) | Value::Parameter(_) => {
            return Err(FlError::new(format!("Can't convert {} to JSON", value)));
        }
    })
}

fn add_to_json_function(
    scope: &dyn Scope,
    name: &str,
    comment: &str,
    pretty: bool,
    samples: Vec<Sample>,
) {
    FlFunction::put_in_scope(
        scope,
        "json",
        name,
        comment,
        vec![Parameter::new_from_spec("value", "Value to convert", "E").unwrap()],
        false,
        Box::new(move |_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let json = to_json(&p[0])?;
            let text = if pretty {
                serde_json::to_string_pretty(&json)
            } else {
                serde_json::to_string(&json)
            };
            Ok(Value::Text(Arc::from(
                text.map_err(|e| FlError::new(format!("Can't convert to JSON: {}", e)))?,
            )))
        }),
        samples,
    );
}

pub fn add_json_functions(scope: &dyn Scope) {
    FlFunction::put_in_scope(
        scope,
        "json",
        "parse-json",
        "Parse a JSON text. null becomes nil, true and false become booleans, numbers become \
         integers (when they fit into 64 bits and have no fraction or exponent) or reals, \
         strings become texts, arrays become lists and objects become dicts.",
        vec![Parameter::new_from_spec("json", "JSON text", "ET").unwrap()],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let json: Json = serde_json::from_str(&p[0].as_text()?)
                .map_err(|e| FlError::new(format!("Invalid JSON: {}", e)))?;
            from_json(json)
        }),
        vec![
            Sample::new("(parse-json \"null\")", "nil"),
            Sample::new("(parse-json \"true\")", "true"),
            Sample::new("(parse-json \"false\")", "false"),
            Sample::new("(parse-json \"42\")", "42"),
            Sample::new("(parse-json \"-7\")", "-7"),
            Sample::new("(parse-json \"1.5\")", "1.5"),
            Sample::new("(parse-json \"1e3\")", "1000"),
            Sample::new("(parse-json \"\\\"a\\\\nb\\\"\")", "\"a\nb\""),
            Sample::new("(parse-json \"[]\")", "()"),
            Sample::new("(parse-json \"[1, \\\"x\\\", [true, null]]\")", "(1 \"x\" (true nil))"),
            Sample::new("(parse-json \"{}\")", "<dict with 0 entries>"),
            Sample::new("(parse-json \"{\\\"a\\\": 1, \\\"b\\\": 2}\")", "<dict with 2 entries>"),
            Sample::new(
                "(dict-get (parse-json \"{\\\"a\\\": [1, 2]}\") \"a\")",
                "(1 2)",
            ),
            Sample::new(
                "(dict-get (dict-get (parse-json \"{\\\"a\\\": {\\\"b\\\": 3}}\") \"a\") \"b\")",
                "3",
            ),
            Sample::new("(parse-json \"{\")", "Error: Invalid JSON: EOF while parsing an object at line 1 column 1"),
            Sample::new("(parse-json \"\")", "Error: Invalid JSON: EOF while parsing a value at line 1 column 0"),
            Sample::new("(parse-json 1)", "Error: Variable json expects Text, but got Integer"),
        ],
    );

    add_to_json_function(
        scope,
        "to-json",
        "Convert a value to a (compact) JSON text. nil becomes null, lists become arrays and \
         dicts become objects (sorted by key, parent dicts are not included). Symbols, functions \
         and non-finite numbers can't be converted.",
        false,
        vec![
            Sample::new("(to-json nil)", "\"null\""),
            Sample::new("(to-json true)", "\"true\""),
            Sample::new("(to-json 42)", "\"42\""),
            Sample::new("(to-json 1.5)", "\"1.5\""),
            Sample::new("(to-json 1.0)", "\"1.0\""),
            Sample::new("(to-json \"a\\\"b\")", "\"\"a\\\"b\"\""),
            Sample::new("(to-json (list))", "\"[]\""),
            Sample::new("(to-json (list 1 true nil \"x\"))", "\"[1,true,null,\"x\"]\""),
            Sample::new(
                "(to-json (dict \"b\" \"\" 2 \"a\" \"\" (list 1)))",
                "\"{\"a\":[1],\"b\":2}\"",
            ),
            Sample::new(
                "(to-json (parse-json \"[1, 2.5, \\\"x\\\", null, true, {\\\"k\\\": []}]\"))",
                "\"[1,2.5,\"x\",null,true,{\"k\":[]}]\"",
            ),
            Sample::new("(to-json (symbol \"x\"))", "Error: Can't convert x to JSON"),
        ],
    );

    add_to_json_function(
        scope,
        "to-json-pretty",
        "Like to-json, but formatted with line breaks and an indentation of two spaces.",
        true,
        vec![
            Sample::new("(to-json-pretty (list))", "\"[]\""),
            Sample::new("(to-json-pretty (list 1 2))", "\"[\n  1,\n  2\n]\""),
            Sample::new(
                "(to-json-pretty (dict \"a\" \"\" 1))",
                "\"{\n  \"a\": 1\n}\"",
            ),
        ],
    );
}
