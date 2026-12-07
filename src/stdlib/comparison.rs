use crate::FlError;
use crate::interpreter::function::{Parameter, Sample};
use crate::{
    Value,
    interpreter::{Engine, FlFunction, Scope},
};
use std::cmp::Ordering;
use std::sync::Arc;

fn bool_to_result(b: bool) -> Result<Value, FlError> {
    if b {
        Ok(Value::Integer(1))
    } else {
        Ok(Value::Integer(0))
    }
}

fn equals(left_value: &Value, right_value: &Value) -> bool {
    match (left_value, right_value) {
        (Value::Nil, Value::Nil) => true,
        (Value::Integer(left), Value::Integer(right)) => left == right,
        (Value::Float(left), Value::Float(right)) => left == right,
        (Value::Float(left), Value::Integer(right)) => *left == *right as f64,
        (Value::Integer(left), Value::Float(right)) => *left as f64 == *right,
        (Value::Text(left), Value::Text(right)) => left == right,
        // Everything else is false
        _ => false,
    }
}

/// Order two values. `Nil` is smaller than everything else. Returns `None` if the values
/// are not comparable (different types, or `NaN` involved); all ordering tests are then false.
fn compare(left_value: &Value, right_value: &Value) -> Option<Ordering> {
    match (left_value, right_value) {
        (Value::Nil, Value::Nil) => Some(Ordering::Equal),
        (Value::Nil, _) => Some(Ordering::Less),
        (_, Value::Nil) => Some(Ordering::Greater),
        (Value::Integer(left), Value::Integer(right)) => left.partial_cmp(right),
        (Value::Float(left), Value::Float(right)) => left.partial_cmp(right),
        (Value::Float(left), Value::Integer(right)) => left.partial_cmp(&(*right as f64)),
        (Value::Integer(left), Value::Float(right)) => (*left as f64).partial_cmp(right),
        (Value::Text(left), Value::Text(right)) => left.partial_cmp(right),
        _ => None,
    }
}

/// Register an ordering function: returns 1 if `test` accepts the ordering of left and right.
fn add_ordering_function(
    scope: &dyn Scope,
    name: &str,
    comment: &str,
    test: fn(Ordering) -> bool,
    samples: Vec<Sample>,
) {
    FlFunction::put_in_scope(
        scope,
        "comparison",
        name,
        comment,
        vec![
            Parameter::new_from_spec("left", "left value to compare", "NIDTE").unwrap(),
            Parameter::new_from_spec("right", "right value to compare", "NIDTE").unwrap(),
        ],
        false,
        Box::new(move |_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            bool_to_result(compare(&p[0], &p[1]).is_some_and(test))
        }),
        samples,
    );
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
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| bool_to_result(equals(&p[0], &p[1]))),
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
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| bool_to_result(!equals(&p[0], &p[1]))),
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

    add_ordering_function(
        scope,
        "lt",
        "Is the left value smaller than the right one?",
        |o| o == Ordering::Less,
        vec![
            Sample::new("(lt nil nil)", "0"),
            Sample::new("(lt nil 1)", "1"),
            Sample::new("(lt 1 nil)", "0"),
            Sample::new("(lt 1 1)", "0"),
            Sample::new("(lt 1 0)", "0"),
            Sample::new("(lt 0 1)", "1"),
            Sample::new("(lt 1.0 1)", "0"),
            Sample::new("(lt 1 1.0)", "0"),
            Sample::new("(lt \"foo\" \"foo\")", "0"),
            Sample::new("(lt \"a\" \"b\")", "1"),
            Sample::new("(lt \"a\" 1)", "0"),
        ],
    );

    add_ordering_function(
        scope,
        "le",
        "Is the left value smaller than or equal to the right one?",
        |o| o != Ordering::Greater,
        vec![
            Sample::new("(le nil nil)", "1"),
            Sample::new("(le nil 1)", "1"),
            Sample::new("(le 1 nil)", "0"),
            Sample::new("(le 1 1)", "1"),
            Sample::new("(le 1 0)", "0"),
            Sample::new("(le 0 1)", "1"),
            Sample::new("(le 1.0 1)", "1"),
            Sample::new("(le 1 1.5)", "1"),
            Sample::new("(le \"foo\" \"foo\")", "1"),
            Sample::new("(le \"b\" \"a\")", "0"),
            Sample::new("(le \"a\" 1)", "0"),
        ],
    );

    add_ordering_function(
        scope,
        "gt",
        "Is the left value greater than the right one?",
        |o| o == Ordering::Greater,
        vec![
            Sample::new("(gt nil nil)", "0"),
            Sample::new("(gt nil 1)", "0"),
            Sample::new("(gt 1 nil)", "1"),
            Sample::new("(gt 1 1)", "0"),
            Sample::new("(gt 1 0)", "1"),
            Sample::new("(gt 0 1)", "0"),
            Sample::new("(gt 1.5 1)", "1"),
            Sample::new("(gt 1 1.0)", "0"),
            Sample::new("(gt \"foo\" \"foo\")", "0"),
            Sample::new("(gt \"b\" \"a\")", "1"),
            Sample::new("(gt \"a\" 1)", "0"),
        ],
    );

    add_ordering_function(
        scope,
        "ge",
        "Is the left value greater than or equal to the right one?",
        |o| o != Ordering::Less,
        vec![
            Sample::new("(ge nil nil)", "1"),
            Sample::new("(ge nil 1)", "0"),
            Sample::new("(ge 1 nil)", "1"),
            Sample::new("(ge 1 1)", "1"),
            Sample::new("(ge 1 0)", "1"),
            Sample::new("(ge 0 1)", "0"),
            Sample::new("(ge 1.0 1)", "1"),
            Sample::new("(ge 1.5 1)", "1"),
            Sample::new("(ge \"foo\" \"foo\")", "1"),
            Sample::new("(ge \"a\" \"b\")", "0"),
            Sample::new("(ge \"a\" 1)", "0"),
        ],
    );
}
