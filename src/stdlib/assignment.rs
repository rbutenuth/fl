use crate::{FlError, ValueTypes};
use crate::interpreter::scope::MapScope;
use crate::interpreter::function::{Parameter, Sample};
use crate::{
    Value,
    interpreter::{FlFunction, Scope},
};
use std::sync::Arc;

fn identifier(value: &Value) -> Result<String, FlError> {
    Ok(match value {
        Value::Parameter(key) => key.symbol.name().to_string(),
        _ => value.as_symbol()?.name().to_string(),
    })
}

pub fn add_assignment_functions(scope: &dyn Scope) {
    FlFunction::put_in_scope(
        scope,
        "assignment",
        "def",
        "comment",
        vec![
            Parameter::new_from_spec("name", "left value to compare", "S").unwrap(),
            Parameter::new_from_spec("value", "right value to compare", "E").unwrap(),
        ],
        false,
        Box::new(move |scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let name = identifier(&p[0])?;
            // "key:spec" restricts the allowed types, e.g. "a:IT".
            let (key, types) = match name.split_once(':') {
                Some((key, spec)) => (key, MapScope::type_from_spec(spec)?),
                None => (name.as_str(), ValueTypes::ALL),
            };
            scope.define(key, types, p[1].clone())?;
            Ok(Value::Nil)
        }),
        vec![
            Sample::new("(def a 42)", "nil"),
            Sample::new("(def b:I 42)", "nil"),
            Sample::new("(def c:T 42)", "Error: Parameter c expects Text, but got Integer"),
            ],
    );
}
