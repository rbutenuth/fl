use crate::{FlError, ValueTypes};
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
            scope.define(&name, ValueTypes::ALL, p[1].clone())?;
            Ok(Value::Nil)
        }),
        vec![Sample::new("(def a 42)", "nil")],
    );
}
