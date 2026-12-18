use crate::interpreter::function::{Parameter, Sample};
use crate::{
    Value,
    interpreter::{Engine, FlFunction, Scope},
};
use crate::interpreter::scope::MapScope;
use crate::interpreter::value::FlLazy;
use crate::{FlError, ValueTypes};
use crate::list::FlList;
use std::sync::Arc;

pub fn add_control_structures_functions(scope: &dyn Scope) {
    FlFunction::put_in_scope(
        &*scope,
        "control-structures",
        "if",
        "Evaluate the first parameter, on true evaluate second parameter and \
         return the result, otherwise nil.",
        vec![
            Parameter::new_from_spec("condition", "A condition", "E").unwrap(),
            Parameter::new_from_spec("evaluated-on-true", "Evaluated when condition is true", "")
                .unwrap(),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            if Engine::evaluate_to_boolean(&p[0], scope)? {
                p[1].evaluate(scope)
            } else {
                Ok(Value::Nil)
            }
        }),
        vec![
            Sample::new("(if 1 2)", "2"),
            Sample::new("(if 0 2)", "nil"),
            Sample::new("(if 1 (/ 1 0))", "Error: division by 0"),
            Sample::new("(if 0 (/ 1 0))", "nil"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "control-structures",
        "if-else",
        "Evaluate the first parameter, on true evaluate second parameter and return the \
         result, otherwise evaluate third parameter and return the result.",
        vec![
            Parameter::new_from_spec("condition", "A condition", "E").unwrap(),
            Parameter::new_from_spec("evaluated-on-true", "Evaluated when condition is true", "")
                .unwrap(),
            Parameter::new_from_spec(
                "evaluated-on-false",
                "Evaluated when condition is false",
                "",
            )
            .unwrap(),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            if Engine::evaluate_to_boolean(&p[0], scope)? {
                p[1].evaluate(scope)
            } else {
                p[2].evaluate(scope)
            }
        }),
        vec![
            Sample::new("(if-else 1 2 3)", "2"),
            Sample::new("(if-else 0 2 3)", "3"),
            Sample::new("(if-else 1 (/ 1 0) 42)", "Error: division by 0"),
            Sample::new("(if-else 0 (/ 1 0) 42)", "42"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "control-structures",
        "cond",
        "Handle condition expression pairs. When the first condition is true, \
         the first expression is executed and the evaluation result is returned. When \
         not, continue with next condition. When the number of parameters is not even, \
         the last one is evaluated when all conditions are false.",
        vec![
            Parameter::new_from_spec(
                "pair-part",
                "A part of the pairs (or the last, not part of a pair)",
                "",
            )
            .unwrap(),
        ],
        true,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let mut i = 0;
            while i < p.len() -1 {
                if Engine::evaluate_to_boolean(&p[i].evaluate(scope)?, scope)? {
                    return p[i + 1].evaluate(scope);
                }
                i += 2;
            }
            match p.get(i) {
                Some(default) => default.evaluate(scope),
                None => Ok(Value::Nil),
            }
        }),
        vec![
            Sample::new("(cond 1 2 3)", "2"),
            Sample::new("(cond 0 2 3)", "3"),
            Sample::new("(cond 0 2)", "nil"),
            Sample::new("(cond 0 1 1 2 3)", "2"),
            Sample::new("(cond 1 2 (/ 1 0))", "2"),
            Sample::new("(cond 0 (/ 1 0) 42)", "42"),
            Sample::new("(cond 1 (/ 1 0) 0 2)", "Error: division by 0"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "control-structures",
        "sequential",
        "Evaluate the parameters, return value of last parameter.",
        vec![Parameter::new_from_spec("element", "Expression to evaluate", "").unwrap()],
        true,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let mut value = Value::Nil;
            for element in p {
                value = element.evaluate(scope)?;
            }
            Ok(value)
        }),
        vec![
            Sample::new("(sequential 1)", "1"),
            Sample::new("(sequential 1 2 3)", "3"),
            Sample::new("(sequential 1 (/ 1 0) 3)", "Error: division by 0"),
            Sample::new("(sequential (/ 1 0) 3)", "Error: division by 0"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "control-structures",
        "scope",
        "Evaluate the expressions within a new scope, return value of last expression.",
        vec![Parameter::new_from_spec("expression", "Expression to evaluate", "").unwrap()],
        true,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let local_scope: Arc<dyn Scope> =
                Arc::new(MapScope::new(Some(Arc::clone(scope))));
            let mut value = Value::Nil;
            for expression in p {
                value = expression.evaluate(&local_scope)?;
            }
            Ok(value)
        }),
        vec![
            Sample::new("(scope 1)", "1"),
            Sample::new("(scope 1 2 3)", "3"),
            Sample::new("(scope 1 (/ 1 0) 3)", "Error: division by 0"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "control-structures",
        "pipeline",
        "Evaluate the expressions within a new scope, return value of last expression. \
         The evaluation result of each expression is bound to the symbol given as \
         parameter pipe-key, so the next expression can use it. \
         The initial valoue of the pipe-key is nil.",
        vec![
            Parameter::new_from_spec("pipe-key", "Symbol the result of the last expression is bound to", "S")
                .unwrap(),
            Parameter::new_from_spec("expression", "Expression to evaluate", "").unwrap(),
        ],
        true,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let pipe_key = &p[0].as_identifier()?;
            let local_scope: Arc<dyn Scope> =
                Arc::new(MapScope::new(Some(Arc::clone(scope))));
            local_scope.define(&pipe_key, ValueTypes::ALL, Value::Nil)?;
            for expression in &p[1..] {
                let value = expression.evaluate(&local_scope)?;
                let _ = local_scope.set(&pipe_key, value.clone())?;
            }
            Ok(local_scope.get(pipe_key))
        }),
        vec![
            Sample::new("(pipeline n n)", "nil"), // pipe symbol is initialized with nil.
            Sample::new("(pipeline x 1)", "1"),
            Sample::new("(pipeline y 2 (+ y 3) (* y 10))", "50"),
            Sample::new("(pipeline z 1 (/ z 0) 3)", "Error: division by 0"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "control-structures",
        "throw",
        "Throw an error with the given message.",
        vec![Parameter::new_from_spec("message", "Message of the error", "ET").unwrap()],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            Err(FlError::new(&*p[0].as_text()?))
        }),
        vec![
            Sample::new("(throw \"oops\")", "Error: oops"),
            Sample::new("(throw 1)", "Error: Variable message expects Text, but got Integer"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "control-structures",
        "throw-with-id",
        "Throw an error with the given message and id.",
        vec![
            Parameter::new_from_spec("message", "Message of the error", "ET").unwrap(),
            Parameter::new_from_spec("id", "Id of the error", "EI").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            Err(FlError::new_with_id(&*p[0].as_text()?, p[1].as_integer()?))
        }),
        vec![
            Sample::new("(throw-with-id \"oops\" 42)", "Error(42): oops"),
            Sample::new(
                "(throw-with-id \"oops\" \"x\")",
                "Error: Variable id expects Integer, but got Text",
            ),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "control-structures",
        "try-catch",
        "Evaluate the given expression and return the result. In case of an error, call \
         catch-function and return its result. The function is called with three parameters: \
         the error message, an id (defaults to 0) and a list with the stack trace. \
         When the catch-function is nil, the error is thrown again.",
        vec![
            Parameter::new_from_spec("expression", "Expression to evaluate", "").unwrap(),
            Parameter::new_from_spec(
                "catch-function",
                "Function with three parameters (message, id, stack-trace), or nil",
                "FNE",
            )
            .unwrap(),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| match p[0].evaluate(scope) {
            Ok(value) => Ok(value),
            Err(error) => match &p[1] {
                Value::Nil => Err(error),
                handler => {
                    // One entry per error in the cause chain: (source function line column).
                    // Reversed, so the root cause comes first and the outermost error last.
                    let mut stack_trace: Vec<Value> = Vec::new();
                    let mut current = Some(&error);
                    while let Some(e) = current {
                        let position = e.position();
                        stack_trace.push(Value::List(FlList::from_vec_values(vec![
                            Value::Text(Arc::from(position.source().as_str())),
                            Value::Text(Arc::from(position.function().as_str())),
                            Value::Integer(position.line() as i64),
                            Value::Integer(position.column() as i64),
                        ])));
                        current = e.cause();
                    }
                    stack_trace.reverse();
                    let handler = handler.as_function()?;
                    handler.call(
                        scope,
                        vec![
                            Value::Text(Arc::from(error.message())),
                            Value::Integer(error.id()),
                            FlLazy::new_evaluated(
                                Value::List(FlList::from_vec_values(stack_trace)),
                                ValueTypes::ALL,
                                "stack-trace".to_string(),
                                Arc::clone(scope),
                            ),
                        ],
                    )
                }
            },
        }),
        vec![
            Sample::new("(try-catch 1 nil)", "1"),
            Sample::new("(try-catch (/ 1 0) nil)", "Error: division by 0"),
            Sample::new("(try-catch (/ 1 0) (lambda (m i s) m))", "\"division by 0\""),
            Sample::new("(try-catch (throw-with-id \"oops\" 42) (lambda (m i s) i))", "42"),
            Sample::new("(try-catch (throw \"oops\") (lambda (m i s) (size s)))", "1"),
            Sample::new("(try-catch (throw \"oops\") (lambda (m i s) s))", "((\"<anonymous>\" \"throw\" 1 13))"),
        ],
    );
}
