use crate::FlError;
use crate::interpreter::function::{Parameter, Sample};
use crate::interpreter::scope::MapScope;
use crate::{
    Value,
    interpreter::{Engine, FlFunction, Scope},
};
use std::sync::Arc;

enum Operator {
    And, Or, Xor,
}

impl Operator {
    pub fn execute(&self, left: bool, right: bool) -> bool {
        match self {
            Operator::And => left && right,
            Operator::Or => left || right,
            Operator::Xor => left ^ right,
            }
        }
    }

fn unlazy(value: Value) -> Value {
    match value {
        Value::Lazy(v) => v.original_expression(),
        other => other,
    }
}

pub fn add_logic_functions(scope: &dyn Scope) {
    FlFunction::put_in_scope(
        &*scope,
        "logic",
        "not",
        "Logical not of value.",
        vec![Parameter::new_from_spec("value", "Values to negate", "E").unwrap()],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            if Engine::evaluate_to_boolean(&p[0], scope)? {
                Ok(Value::Integer(0))
            } else {
                Ok(Value::Integer(1))
            }
        }),
        vec![
            Sample::new("(not 1)", "0"),
            Sample::new("(not 0)", "1"),
            Sample::new("(not \"\")", "1"),
            Sample::new("(not \"foo\")", "0"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "logic",
        "is-symbol",
        "Is the value a symbol?",
        vec![Parameter::new_from_spec("value", "Symbol?", "L").unwrap()],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            Ok(match unlazy(p[0].clone()) {
                Value::Symbol(_) => Value::Integer(1),
                _ => Value::Integer(0),
            })
        }),
        vec![
            Sample::new("(is-symbol foo)", "1"),
            Sample::new("(is-symbol \"foo\")", "0"),
            Sample::new("(is-symbol '(a b))", "0"),
            Sample::new("(is-symbol (+ 3 4))", "0"),
            Sample::new("(is-symbol 42)", "0"),
        ],
    );
}
