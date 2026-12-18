use crate::FlError;
use crate::interpreter::function::{Parameter, Sample};
use crate::{
    Value,
    interpreter::{FlFunction, Scope},
};
use std::cmp::Ordering;
use std::sync::Arc;

fn bool_to_result(b: bool) -> Result<Value, FlError> {
    Ok(Value::Boolean(b))
}

fn equals(left_value: &Value, right_value: &Value) -> bool {
    match (left_value, right_value) {
        (Value::Nil, Value::Nil) => true,
        (Value::Boolean(left), Value::Boolean(right)) => left == right,
        (Value::Integer(left), Value::Integer(right)) => left == right,
        (Value::Real(left), Value::Real(right)) => left == right,
        (Value::Real(left), Value::Integer(right)) => *left == *right as f64,
        (Value::Integer(left), Value::Real(right)) => *left as f64 == *right,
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
        (Value::Boolean(left), Value::Boolean(right)) => left.partial_cmp(right),
        (Value::Integer(left), Value::Integer(right)) => left.partial_cmp(right),
        (Value::Real(left), Value::Real(right)) => left.partial_cmp(right),
        (Value::Real(left), Value::Integer(right)) => left.partial_cmp(&(*right as f64)),
        (Value::Integer(left), Value::Real(right)) => (*left as f64).partial_cmp(right),
        (Value::Text(left), Value::Text(right)) => left.partial_cmp(right),
        _ => None,
    }
}

/// Register an ordering function: returns true if `test` accepts the ordering of left and right.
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
            Parameter::new_from_spec("left", "left value to compare", "NBIRTE").unwrap(),
            Parameter::new_from_spec("right", "right value to compare", "NBIRTE").unwrap(),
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
            Parameter::new_from_spec("left", "left value to compare", "NBIRTE").unwrap(),
            Parameter::new_from_spec("right", "right value to compare", "NBIRTE").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| bool_to_result(equals(&p[0], &p[1]))),
        vec![
            Sample::new("(eq nil nil)", "true"),
            Sample::new("(eq true true)", "true"),
            Sample::new("(eq true false)", "false"),
            Sample::new("(eq true 1)", "false"),
            Sample::new("(eq nil 1)", "false"),
            Sample::new("(eq 1 nil)", "false"),
            Sample::new("(eq 1 1)", "true"),
            Sample::new("(eq 1 0)", "false"),
            Sample::new("(eq 1.0 1)", "true"),
            Sample::new("(eq 1 1.0)", "true"),
            Sample::new("(eq \"foo\" \"foo\")", "true"),
            Sample::new("(eq \"foo\" \"bar\")", "false"),
            Sample::new("(eq \"foo\" 1)", "false"),
            Sample::new("(eq 1 \"foo\")", "false"),
            Sample::new("(eq 1 \"1\")", "false"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "comparison",
        "ne",
        "Compare two values for not equality.",
        vec![
            Parameter::new_from_spec("left", "left value to compare", "NBIRTE").unwrap(),
            Parameter::new_from_spec("right", "right value to compare", "NBIRTE").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| bool_to_result(!equals(&p[0], &p[1]))),
        vec![
            Sample::new("(ne nil nil)", "false"),
            Sample::new("(ne nil 1)", "true"),
            Sample::new("(ne 1 nil)", "true"),
            Sample::new("(ne 1 1)", "false"),
            Sample::new("(ne 1 0)", "true"),
            Sample::new("(ne 1.0 1)", "false"),
            Sample::new("(ne 1 1.0)", "false"),
            Sample::new("(ne \"foo\" \"foo\")", "false"),
            Sample::new("(ne \"foo\" \"bar\")", "true"),
            Sample::new("(ne \"foo\" 1)", "true"),
            Sample::new("(ne 1 \"foo\")", "true"),
            Sample::new("(ne 1 \"1\")", "true"),
        ],
    );

    add_ordering_function(
        scope,
        "lt",
        "Is the left value smaller than the right one?",
        |o| o == Ordering::Less,
        vec![
            Sample::new("(lt nil nil)", "false"),
            Sample::new("(lt nil 1)", "true"),
            Sample::new("(lt 1 nil)", "false"),
            Sample::new("(lt 1 1)", "false"),
            Sample::new("(lt 1 0)", "false"),
            Sample::new("(lt 0 1)", "true"),
            Sample::new("(lt 1.0 1)", "false"),
            Sample::new("(lt 1 1.0)", "false"),
            Sample::new("(lt \"foo\" \"foo\")", "false"),
            Sample::new("(lt \"a\" \"b\")", "true"),
            Sample::new("(lt \"a\" 1)", "false"),
        ],
    );

    add_ordering_function(
        scope,
        "le",
        "Is the left value smaller than or equal to the right one?",
        |o| o != Ordering::Greater,
        vec![
            Sample::new("(le nil nil)", "true"),
            Sample::new("(le nil 1)", "true"),
            Sample::new("(le 1 nil)", "false"),
            Sample::new("(le 1 1)", "true"),
            Sample::new("(le 1 0)", "false"),
            Sample::new("(le 0 1)", "true"),
            Sample::new("(le 1.0 1)", "true"),
            Sample::new("(le 1 1.5)", "true"),
            Sample::new("(le \"foo\" \"foo\")", "true"),
            Sample::new("(le \"b\" \"a\")", "false"),
            Sample::new("(le \"a\" 1)", "false"),
        ],
    );

    add_ordering_function(
        scope,
        "gt",
        "Is the left value greater than the right one?",
        |o| o == Ordering::Greater,
        vec![
            Sample::new("(gt nil nil)", "false"),
            Sample::new("(gt nil 1)", "false"),
            Sample::new("(gt 1 nil)", "true"),
            Sample::new("(gt 1 1)", "false"),
            Sample::new("(gt 1 0)", "true"),
            Sample::new("(gt 0 1)", "false"),
            Sample::new("(gt 1.5 1)", "true"),
            Sample::new("(gt 1 1.0)", "false"),
            Sample::new("(gt \"foo\" \"foo\")", "false"),
            Sample::new("(gt \"b\" \"a\")", "true"),
            Sample::new("(gt \"a\" 1)", "false"),
        ],
    );

    add_ordering_function(
        scope,
        "ge",
        "Is the left value greater than or equal to the right one?",
        |o| o != Ordering::Less,
        vec![
            Sample::new("(ge nil nil)", "true"),
            Sample::new("(ge nil 1)", "false"),
            Sample::new("(ge 1 nil)", "true"),
            Sample::new("(ge 1 1)", "true"),
            Sample::new("(ge 1 0)", "true"),
            Sample::new("(ge 0 1)", "false"),
            Sample::new("(ge 1.0 1)", "true"),
            Sample::new("(ge 1.5 1)", "true"),
            Sample::new("(ge \"foo\" \"foo\")", "true"),
            Sample::new("(ge \"a\" \"b\")", "false"),
            Sample::new("(ge \"a\" 1)", "false"),
        ],
    );
}
