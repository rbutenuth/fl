use crate::interpreter::function::{Parameter, Sample};
use crate::interpreter::{Engine, FlFunction, Scope};
use crate::interpreter::value::FlLazy;
use crate::{Value, ValueTypes};
use std::sync::Arc;

pub fn add_loop_functions(scope: &dyn Scope) {
    FlFunction::put_in_scope(
        scope,
        "loops",
        "while",
        "Execute code while condition returns true. Return value is the value of the last \
         evaluated expression of the code (nil when the code was never executed). \
         The code can be one or more expressions.",
        vec![
            Parameter::new_from_spec("condition", "Condition, evaluated before each iteration", "")
                .unwrap(),
            Parameter::new_from_spec("code", "Expression to evaluate in each iteration", "")
                .unwrap(),
        ],
        true,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let mut result = Value::Nil;
            while Engine::evaluate_to_boolean(&p[0].evaluate(scope)?, scope)? {
                for expression in &p[1..] {
                    result = expression.evaluate(scope)?;
                }
            }
            Ok(result)
        }),
        vec![
            Sample::new("(while 0 1)", "nil"),
            Sample::new("(sequential (def c 3) (while (gt c 0) (set c (- c 1))))", "1"),
            Sample::new(
                "(sequential (def c 3) (def s 0) (while (gt c 0) (set s (+ s c)) (set c (- c 1))) s)",
                "6",
            ),
            Sample::new("(while 1 (/ 1 0))", "Error: division by 0"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "loops",
        "for-each",
        "Apply a lambda to all list elements, return the result of the last call (nil for an \
         empty list). The lambda receives two parameters: List element, index (starting from 0).",
        vec![
            Parameter::new_from_spec("lambda", "Function with parameters element and index", "FE")
                .unwrap(),
            Parameter::new_from_spec("values", "The list to iterate over", "LE").unwrap(),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let function = p[0].as_function()?;
            let mut result = Value::Nil;
            for (index, element) in p[1].as_list()?.into_iter().enumerate() {
                result = function.call(
                    scope,
                    vec![
                        FlLazy::new_evaluated(
                            element,
                            ValueTypes::ALL,
                            "element".to_string(),
                            Arc::clone(scope),
                        ),
                        Value::Integer(index as i64),
                    ],
                )?;
            }
            Ok(result)
        }),
        vec![
            Sample::new("(for-each (lambda (e i) e) '())", "nil"),
            Sample::new("(for-each (lambda (e i) (* e 2)) '(1 2 3))", "6"),
            Sample::new("(for-each (lambda (e i) i) '(7 8 9))", "2"),
            Sample::new("(for-each (lambda (e i) e) '((1 2) (3 4)))", "(3 4)"),
            Sample::new(
                "(sequential (def s 0) (for-each (lambda (e i) (set s (+ s e))) '(1 2 3)) s)",
                "6",
            ),
            Sample::new("(for-each (lambda (e i) (/ e 0)) '(1))", "Error: division by 0"),
        ],
    );

    for (name, inclusive) in [("from-to", false), ("from-to-inclusive", true)] {
        FlFunction::put_in_scope(
            scope,
            "loops",
            name,
            if inclusive {
                "Apply a lambda to all integers from start (inclusive) to end (inclusive). \
                 End may be smaller than start, in this case the sequence is decreasing. \
                 The lambda must accept one parameter, the current number. \
                 Result is the result of the last lambda evaluation (nil when never called)."
            } else {
                "Apply a lambda to all integers from start (inclusive) to end (exclusive). \
                 End may be smaller than start, in this case the sequence is decreasing. \
                 The lambda must accept one parameter, the current number. \
                 Result is the result of the last lambda evaluation (nil when never called)."
            },
            vec![
                Parameter::new_from_spec("lambda", "Function with one parameter", "FE").unwrap(),
                Parameter::new_from_spec("start", "First number (inclusive)", "IE").unwrap(),
                Parameter::new_from_spec("end", "Last number", "IE").unwrap(),
            ],
            false,
            Box::new(move |scope: &Arc<dyn Scope>, p: &Vec<Value>| {
                let function = p[0].as_function()?;
                let start = p[1].as_integer()?;
                let end = p[2].as_integer()?;
                let mut result = Value::Nil;
                if start == end && !inclusive {
                    return Ok(result);
                }
                let delta: i64 = if end >= start { 1 } else { -1 };
                let mut current = start;
                loop {
                    if !inclusive && current == end {
                        break;
                    }
                    result = function.call(scope, vec![Value::Integer(current)])?;
                    if inclusive && current == end {
                        break;
                    }
                    // Can only overflow when end is i64::MIN/MAX and not reached (exclusive).
                    match current.checked_add(delta) {
                        Some(next) => current = next,
                        None => break,
                    }
                }
                Ok(result)
            }),
            if inclusive {
                vec![
                    Sample::new("(from-to-inclusive (lambda (i) i) 1 3)", "3"),
                    Sample::new("(from-to-inclusive (lambda (i) i) 3 1)", "1"),
                    Sample::new("(from-to-inclusive (lambda (i) i) 2 2)", "2"),
                    Sample::new(
                        "(sequential (def s 0) (from-to-inclusive (lambda (i) (set s (+ s i))) 1 4) s)",
                        "10",
                    ),
                    Sample::new("(from-to-inclusive (lambda (i) (/ 1 0)) 1 2)", "Error: division by 0"),
                ]
            } else {
                vec![
                    Sample::new("(from-to (lambda (i) i) 1 3)", "2"),
                    Sample::new("(from-to (lambda (i) i) 3 1)", "2"),
                    Sample::new("(from-to (lambda (i) i) 2 2)", "nil"),
                    Sample::new(
                        "(sequential (def s 0) (from-to (lambda (i) (set s (+ s i))) 1 4) s)",
                        "6",
                    ),
                    Sample::new("(from-to (lambda (i) (/ 1 0)) 1 2)", "Error: division by 0"),
                ]
            },
        );
    }
}

/*
from-to-inclusive
Apply a lambda to all numbers from start (inclusive) to end (inclusive). start and end must be numbers. end may be smaller then start, in this case to sequence of numbers is decreasing. The lambda must accept one parameter, the current number. Result is the result of the last lambda evaluation.

(from-to-inclusive lambda start end)
from-to
Apply a lambda to all numbers from start (inclusive) to end (exclusive). start and end must be numbers. end may be smaller then start, in this case to sequence of numbers is decreasing. The lambda must accept one parameter, the current number. Result is the result of the last lambda evaluation.

(from-to lambda start end)
*/