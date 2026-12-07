use crate::FlError;
use crate::interpreter::function::{Parameter, Sample};
use crate::{
    Value,
    interpreter::{Engine, FlFunction, Scope},
};
use std::sync::Arc;

pub fn fl_equals(left_value: &Value, right_value: &Value) -> bool {
    match (left_value, right_value) {
        (Value::Nil, Value::Nil) => true,
        (Value::Integer(left), Value::Integer(right)) => left == right,
        (Value::Float(left), Value::Float(right)) => left == right,
        (Value::Float(left), Value::Integer(right)) => *left == *right as f64,
        (Value::Integer(left), Value::Float(right)) => *left as f64 == *right,
        (Value::Text(left), Value::Text(right)) => left == right,
        (Value::Symbol(left), Value::Symbol(right)) => left == right,
        // Everything else is false
        _ => false,
    }
}

pub fn add_comparison_functions(scope: &dyn Scope) {
    FlFunction::put_in_scope(
        &*scope,
        "comparison",
        "eq",
        "Compare two values for equality.",
        vec![
            Parameter::new_from_spec("left", "left value to compare", "NIDTE").unwrap(),
            Parameter::new_from_spec("right", "right value to compare", "NIDTE").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            if fl_equals(&p[0], &p[1]) {
                Ok(Value::Integer(1))
            } else {
                Ok(Value::Integer(0))
            }
        }),
        vec![
            Sample::new("(eq nil nil)", "1"),
            Sample::new("(eq nil 1)", "0"),
            Sample::new("(eq 1 nil)", "0"),
            Sample::new("(eq 1 1)", "1"),
            Sample::new("(eq 1 0)", "0"),
            Sample::new("(eq 1.0 1)", "1"),
            Sample::new("(eq 1 1.0)", "1"),
            Sample::new("(eq \"foo\" \"foo\")", "1"),
            Sample::new("(eq \"foo\" \"bar\")", "0"),
            Sample::new("(eq \"foo\" 1)", "0"),
            Sample::new("(eq 1 \"foo\")", "0"),
            Sample::new("(eq 1 \"1\")", "0"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "comparison",
        "ne",
        "Compare two values for not equality.",
        vec![
            Parameter::new_from_spec("left", "left value to compare", "NIDTE").unwrap(),
            Parameter::new_from_spec("right", "right value to compare", "NIDTE").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            if fl_equals(&p[0], &p[1]) {
                Ok(Value::Integer(0))
            } else {
                Ok(Value::Integer(1))
            }
        }),
        vec![
            Sample::new("(ne nil nil)", "0"),
            Sample::new("(ne nil 1)", "1"),
            Sample::new("(ne 1 nil)", "1"),
            Sample::new("(ne 1 1)", "0"),
            Sample::new("(ne 1 0)", "1"),
            Sample::new("(ne 1.0 1)", "0"),
            Sample::new("(ne 1 1.0)", "0"),
            Sample::new("(ne \"foo\" \"foo\")", "0"),
            Sample::new("(ne \"foo\" \"bar\")", "1"),
            Sample::new("(ne \"foo\" 1)", "1"),
            Sample::new("(ne 1 \"foo\")", "1"),
            Sample::new("(ne 1 \"1\")", "1"),
        ],
    );
}
