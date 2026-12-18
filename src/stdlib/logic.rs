use crate::FlError;
use crate::interpreter::function::{Parameter, Sample};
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

fn compute(operator: Operator, values: &Vec<Value>, scope:&Arc<dyn Scope>) -> Result<Value, FlError> {
    let mut acc = matches!(operator, Operator::And);
    for value in values {
        // short circuit evaluation for "and" and "or"
        if matches!(operator, Operator::And) && !acc {
            return Ok(Value::Boolean(false))
        }
        if matches!(operator, Operator::Or) && acc {
            return Ok(Value::Boolean(true))
        }
        match operator {
            Operator::And => acc &= Engine::evaluate_to_boolean(&value.evaluate(scope)?, scope)?,
            Operator::Or => acc |= Engine::evaluate_to_boolean(&value.evaluate(scope)?, scope)?,
            Operator::Xor => acc ^= Engine::evaluate_to_boolean(&value.evaluate(scope)?, scope)?,
        }
    }
    return Ok(Value::Boolean(acc))
}


/// Register a function with one eager parameter that returns true if `test` accepts the
/// evaluated value and false otherwise.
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
            Ok(Value::Boolean(test(&p[0])))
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
            Ok(Value::Boolean(!Engine::evaluate_to_boolean(&p[0], scope)?))
        }),
        vec![
            Sample::new("(not true)", "false"),
            Sample::new("(not false)", "true"),
            Sample::new("(not 1)", "false"),
            Sample::new("(not 0)", "true"),
            Sample::new("(not \"\")", "true"),
            Sample::new("(not \"foo\")", "false"),
        ],
    );

    add_type_predicate(
        scope,
        "is-boolean",
        "Is the value a boolean (true or false)?",
        |v| matches!(v, Value::Boolean(_)),
        vec![
            Sample::new("(is-boolean true)", "true"),
            Sample::new("(is-boolean false)", "true"),
            Sample::new("(is-boolean 1)", "false"),
            Sample::new("(is-boolean (eq 1 1))", "true"),
        ],
    );

    add_type_predicate(
        scope,
        "is-symbol",
        "Is the value a symbol?",
        |v| matches!(v, Value::Symbol(_)),
        vec![
            Sample::new("(is-symbol 'foo)", "true"),
            Sample::new("(is-symbol \"foo\")", "false"),
            Sample::new("(is-symbol '(a b))", "false"),
            Sample::new("(is-symbol (+ 3 4))", "false"),
            Sample::new("(is-symbol 42)", "false"),
        ],
    );

    add_type_predicate(
        scope,
        "is-integer",
        "Is the value an integer?",
        |v| matches!(v, Value::Integer(_)),
        vec![
            Sample::new("(is-integer 42)", "true"),
            Sample::new("(is-integer 4.2)", "false"),
            Sample::new("(is-integer (+ 3 4))", "true"),
            Sample::new("(is-integer \"42\")", "false"),
        ],
    );

    add_type_predicate(
        scope,
        "is-double",
        "Is the value a double (floating point number)?",
        |v| matches!(v, Value::Real(_)),
        vec![
            Sample::new("(is-double 4.2)", "true"),
            Sample::new("(is-double 42)", "false"),
            Sample::new("(is-double (/ 3.0 2))", "true"),
        ],
    );

    add_type_predicate(
        scope,
        "is-number",
        "Is the value a number (integer or double)?",
        |v| matches!(v, Value::Integer(_) | Value::Real(_)),
        vec![
            Sample::new("(is-number 42)", "true"),
            Sample::new("(is-number 4.2)", "true"),
            Sample::new("(is-number \"42\")", "false"),
        ],
    );

    add_type_predicate(
        scope,
        "is-string",
        "Is the value a string?",
        |v| matches!(v, Value::Text(_)),
        vec![
            Sample::new("(is-string \"foo\")", "true"),
            Sample::new("(is-string 42)", "false"),
            Sample::new("(is-string '(a b))", "false"),
        ],
    );

    add_type_predicate(
        scope,
        "is-list",
        "Is the value a list?",
        |v| matches!(v, Value::List(_)),
        vec![
            Sample::new("(is-list '(a b))", "true"),
            Sample::new("(is-list 42)", "false"),
            Sample::new("(is-list \"foo\")", "false"),
        ],
    );

    add_type_predicate(
        scope,
        "is-dict",
        "Is the value a dictionary?",
        |v| matches!(v, Value::Dict(_)),
        vec![
            Sample::new("(is-dict 42)", "false"),
            Sample::new("(is-dict '(a b))", "false"),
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
            Sample::new("(and 1 1)", "true"), 
            Sample::new("(and 1 0)", "false"),
            Sample::new("(and)", "true"),
            Sample::new("(and 0 (/ 1 0))", "false"), // no error, short circuit evaluation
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
            Sample::new("(or 1 1)", "true"), 
            Sample::new("(or 1 0)", "true"),
            Sample::new("(or 0 1)", "true"),
            Sample::new("(or)", "false"),
            Sample::new("(or 1 (/ 1 0))", "true"), // no error, short circuit evaluation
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
            Sample::new("(xor 1 1)", "false"), 
            Sample::new("(xor 1 0)", "true"),
            Sample::new("(xor)", "false"),
        ],
    );

}
