use crate::interpreter::function::{Parameter, Sample};
use crate::interpreter::scope::MapScope;
use crate::list::FlList;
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

/// The unevaluated expression behind a (non eager) argument.
fn unevaluated(value: &Value, scope: &Arc<dyn Scope>) -> Result<Value, FlError> {
    match value {
        Value::Parameter(p) => p.quote(scope),
        Value::Lazy(lazy) => Ok(lazy.original_expression()),
        other => Ok(other.clone()),
    }
}

/// Match the pattern `target` (symbols, optionally with `:types`, and nested lists)
/// against `value`. Returns false when the shapes differ, otherwise the bindings are
/// appended to `bindings`. Pattern elements which are neither symbol nor list are an error.
fn match_pattern(
    target: &FlList,
    value: &FlList,
    bindings: &mut Vec<(String, ValueTypes, Value)>,
) -> Result<bool, FlError> {
    if target.len() != value.len() {
        return Ok(false);
    }
    for (t, v) in target.into_iter().zip(value.into_iter()) {
        match (&t, &v) {
            (Value::List(t_list), Value::List(v_list)) => {
                if !match_pattern(t_list, v_list, bindings)? {
                    return Ok(false);
                }
            }
            (Value::List(_), _) => return Ok(false),
            _ => {
                let (key, types) = identifier_and_types(&t)?;
                bindings.push((key, types, v));
            }
        }
    }
    Ok(true)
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
        "match-def",
        "Pattern matching with deconstruction of lists, defines the matched variables \
            in the current scope. Useful for functions which return a list of results. \
            The pattern is a list of names (with optional : followed by allowed types) \
            and nested lists. Returns 1 if the value matches the pattern, otherwise 0 \
            and nothing is defined. The variables must be unbound in current scope.",
        vec![
            Parameter::new_from_spec("pattern", "list of names and nested lists", "L").unwrap(),
            Parameter::new_from_spec("value", "list of values to assign.", "LE").unwrap(),
        ],
        false,
        Box::new(move |scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let target = unevaluated(&p[0], scope)?.as_list()?;
            let value = p[1].as_list()?;
            let mut bindings = Vec::new();
            if !match_pattern(&target, &value, &mut bindings)? {
                return Ok(Value::Integer(0));
            }
            let mut defined: Vec<&str> = Vec::new();
            for (key, types, v) in &bindings {
                if let Err(e) = scope.define(key, *types, v.clone()) {
                    // All or nothing: remove what was defined so far.
                    for done in defined {
                        let _ = scope.undefine(done);
                    }
                    return Err(e);
                }
                defined.push(key);
            }
            Ok(Value::Integer(1))
        }),
        vec![
            Sample::new("(match-def (a b) '(42 43))", "1"),
            Sample::new(
                "(list (match-def (a (b:i c)) '(42 (43 44))) a b c)",
                "(1 42 43 44)",
            ),
            Sample::new("(list (match-def (a b) '(42)) (eq a nil))", "(0 1)"),
            Sample::new("(match-def (a (b c)) '(42 43))", "0"),
            Sample::new(
                "(match-def (a a) '(1 2))",
                "Error: \"a\" is already defined in scope",
            ),
            Sample::new(
                "(match-def (a:t) '(1))",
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
    // def-field
}
