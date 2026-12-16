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
}
