use crate::interpreter::function::{Parameter, Sample};
use crate::interpreter::{Engine, FlFunction, Scope};
use crate::Value;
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
}
