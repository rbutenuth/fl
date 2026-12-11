use crate::interpreter::function::{Parameter, Sample};
use crate::interpreter::scope::MapScope;
use crate::{FlError, ValueTypes};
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

fn identifier_and_types(value: &Value) -> Result<(String, ValueTypes), FlError> {
    let name = identifier(value)?;
    // "key:spec" restricts the allowed types, e.g. "a:IT".
    let (key, types) = match name.split_once(':') {
        Some((key, spec)) => (key, MapScope::type_from_spec(spec)?),
        None => (name.as_str(), ValueTypes::ALL),
    };
    Ok((String::from(key), types))
}

pub fn add_assignment_functions(scope: &dyn Scope) {
    FlFunction::put_in_scope(
        scope,
        "assignment",
        "def",
        "Define a variable in the current scope, with optional type. \
            Variable must be unbound in current scope.",
        vec![
            Parameter::new_from_spec(
                "name",
                "variable name, may be contain a : followed by allowed types.",
                "S",
            )
            .unwrap(),
            Parameter::new_from_spec("value", "value to assign.", "E").unwrap(),
        ],
        false,
        Box::new(move |scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let (key, types) = identifier_and_types(&p[0])?;
            scope.define(&key, types, p[1].clone())?;
            Ok(Value::Nil)
        }),
        vec![
            Sample::new("(def a 42)", "nil"),
            Sample::new("(def a:I 42)", "nil"),
            Sample::new(
                "(def a:t 42)",
                "Error: Variable a expects Text, but got Integer",
            ),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "assignment",
        "def-global",
        "Define a variable in the glocal scope (use with care), with optional type. \
            Variable must be unbound in global scope.",
        vec![
            Parameter::new_from_spec(
                "name",
                "variable name, may be contain a : followed by allowed types",
                "S",
            )
            .unwrap(),
            Parameter::new_from_spec("value", "value to assign", "E").unwrap(),
        ],
        false,
        Box::new(move |scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let (key, types) = identifier_and_types(&p[0])?;
            scope.define_global(&key, types, p[1].clone())?;
            Ok(Value::Nil)
        }),
        vec![Sample::new(
            "(list (def-global global-name 42)(undef global-name))",
            "(nil 42)",
        )],
    );

    FlFunction::put_in_scope(
        scope,
        "assignment",
        "undef",
        "Remove a variable in the scope (current or recursive in parent). \
            Returns the value with this name in the scope stored so far.",
        vec![Parameter::new_from_spec("name", "variable name", "S").unwrap()],
        false,
        Box::new(move |scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let key = identifier(&p[0])?;
            scope.undefine(&key)
        }),
        vec![Sample::new(
            "(list (def-global global-name 42)(undef global-name))",
            "(nil 42)",
        )],
    );

    FlFunction::put_in_scope(
        scope,
        "assignment",
        "set",
        "Change a variable value in the current scope. \
            Variable must be bound in current scope or in one of the parents. \
            Returns the old variable value.",
        vec![
            Parameter::new_from_spec("name", "variable name", "S").unwrap(),
            Parameter::new_from_spec("value", "value to assign.", "E").unwrap(),
        ],
        false,
        Box::new(move |scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let key = identifier(&p[0])?;
            scope.set(&key, p[1].clone())
        }),
        vec![
            Sample::new("(list (def a:i 42) (set a 43))", "(nil 42)"),
            Sample::new("(set a 42)", "Error: No mapping for \"a\""),
        ],
    );

    // others functions in fpl:
    // put
    // match-put
    // put-global
    // set
    // def-field
}
