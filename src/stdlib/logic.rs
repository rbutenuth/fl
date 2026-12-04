use crate::FlError;
use crate::interpreter::function::{Parameter, Sample};
use crate::interpreter::scope::MapScope;
use crate::{
    Value,
    interpreter::{Engine, FlFunction, Scope},
};
use std::sync::Arc;

enum Operator {
    And,
    Or,
    Xor,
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

fn compute(operator: Operator, values: &Vec<Value>, scope:&Arc<dyn Scope>) -> Result<Value, FlError> {
    let mut acc = matches!(operator, Operator::And);
    for value in values {
        // short circuit evaluation for "and" and "or"
        if matches!(operator, Operator::And) && !acc {
            return Ok(Value::Integer(0))
        }
        if matches!(operator, Operator::Or) && acc {
            return Ok(Value::Integer(1))
        }
        match operator {
            Operator::And => acc &= Engine::evaluate_to_boolean(&value.evaluate(scope)?, scope)?,
            Operator::Or => acc |= Engine::evaluate_to_boolean(&value.evaluate(scope)?, scope)?,
            Operator::Xor => acc ^= Engine::evaluate_to_boolean(&value.evaluate(scope)?, scope)?,
        }
    }
    return Ok(Value::Integer(if acc { 1 } else {0 }))
}


/// Register a function with one eager parameter that returns 1 if `test` accepts the
/// evaluated value and 0 otherwise.
fn add_type_predicate(
    scope: &dyn Scope,
    name: &str,
    comment: &str,
    test: fn(&Value) -> bool,
    samples: Vec<Sample>,
) {
    FlFunction::put_in_scope(
        scope,
        "logic",
        name,
        comment,
        vec![Parameter::new_from_spec("value", "Value to check", "E").unwrap()],
        false,
        Box::new(move |_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            Ok(Value::Integer(if test(&p[0]) { 1 } else { 0 }))
        }),
        samples,
    );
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

    add_type_predicate(
        scope,
        "is-symbol",
        "Is the value a symbol?",
        |v| matches!(v, Value::Symbol(_)),
        vec![
            Sample::new("(is-symbol 'foo)", "1"),
            Sample::new("(is-symbol \"foo\")", "0"),
            Sample::new("(is-symbol '(a b))", "0"),
            Sample::new("(is-symbol (+ 3 4))", "0"),
            Sample::new("(is-symbol 42)", "0"),
        ],
    );

    add_type_predicate(
        scope,
        "is-integer",
        "Is the value an integer?",
        |v| matches!(v, Value::Integer(_)),
        vec![
            Sample::new("(is-integer 42)", "1"),
            Sample::new("(is-integer 4.2)", "0"),
            Sample::new("(is-integer (+ 3 4))", "1"),
            Sample::new("(is-integer \"42\")", "0"),
        ],
    );

    add_type_predicate(
        scope,
        "is-double",
        "Is the value a double (floating point number)?",
        |v| matches!(v, Value::Float(_)),
        vec![
            Sample::new("(is-double 4.2)", "1"),
            Sample::new("(is-double 42)", "0"),
            Sample::new("(is-double (/ 3.0 2))", "1"),
        ],
    );

    add_type_predicate(
        scope,
        "is-number",
        "Is the value a number (integer or double)?",
        |v| matches!(v, Value::Integer(_) | Value::Float(_)),
        vec![
            Sample::new("(is-number 42)", "1"),
            Sample::new("(is-number 4.2)", "1"),
            Sample::new("(is-number \"42\")", "0"),
        ],
    );

    add_type_predicate(
        scope,
        "is-string",
        "Is the value a string?",
        |v| matches!(v, Value::Text(_)),
        vec![
            Sample::new("(is-string \"foo\")", "1"),
            Sample::new("(is-string 42)", "0"),
            Sample::new("(is-string '(a b))", "0"),
        ],
    );

    add_type_predicate(
        scope,
        "is-list",
        "Is the value a list?",
        |v| matches!(v, Value::List(_)),
        vec![
            Sample::new("(is-list '(a b))", "1"),
            Sample::new("(is-list 42)", "0"),
            Sample::new("(is-list \"foo\")", "0"),
        ],
    );

    add_type_predicate(
        scope,
        "is-object",
        "Is the value an object?",
        |v| matches!(v, Value::Object()),
        vec![
            Sample::new("(is-object 42)", "0"),
            Sample::new("(is-object '(a b))", "0"),
        ],
    );

    add_type_predicate(
        scope,
        "is-map",
        "Is the value a map?",
        |v| matches!(v, Value::Map()),
        vec![
            Sample::new("(is-map 42)", "0"),
            Sample::new("(is-map '(a b))", "0"),
        ],
    );

        FlFunction::put_in_scope(
        &*scope,
        "logic",
        "and",
        "Logical and of values, uses lazy short circuit evaluation.",
        vec![Parameter::new_from_spec("value", "Values to and", "").unwrap()],
        true,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| compute(Operator::And, p, scope)),
        vec![
            Sample::new("(and 1 1)", "1"), 
            Sample::new("(and 1 0)", "0"),
            Sample::new("(and)", "1"),
            Sample::new("(and 0 (/ 1 0))", "0"), // no error, short circuit evaluation
            Sample::new("(and (/ 1 0) 0)", "Error: division by 0"),
        ],
    );

        FlFunction::put_in_scope(
        &*scope,
        "logic",
        "or",
        "Logical or of values, uses lazy short circuit evaluation.",
        vec![Parameter::new_from_spec("value", "Values to or", "").unwrap()],
        true,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| compute(Operator::Or, p, scope)),
        vec![
            Sample::new("(or 1 1)", "1"), 
            Sample::new("(or 1 0)", "1"),
            Sample::new("(or 0 1)", "1"),
            Sample::new("(or)", "0"),
            Sample::new("(or 1 (/ 1 0))", "1"), // no error, short circuit evaluation
            Sample::new("(or (/ 1 0) 0)", "Error: division by 0"),
        ],
    );

        FlFunction::put_in_scope(
        &*scope,
        "logic",
        "xor",
        "Logical xor of values.",
        vec![Parameter::new_from_spec("value", "Values to xor", "").unwrap()],
        true,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| compute(Operator::Xor, p, scope)),
        vec![
            Sample::new("(xor 1 1)", "0"), 
            Sample::new("(xor 1 0)", "1"),
            Sample::new("(xor)", "0"),
        ],
    );

}
