use crate::interpreter::function::{Parameter, Sample};
use crate::{
    Value,
    interpreter::{Engine, FlFunction, Scope},
};
use crate::interpreter::scope::MapScope;
use crate::FlError;
use std::sync::Arc;

pub fn add_logic_functions(scope: &dyn Scope) {
        FlFunction::put_in_scope(
        &*scope,
        "logic",
        "not",
        "Logical not of value.",
        vec![Parameter::new_from_spec("value", "Values to negate", "E").unwrap()],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| 
            if Engine::evaluate_to_boolean(&p[0], scope)? {
                Ok(Value::Integer(0))
            } else {
                Ok(Value::Integer(1))
            }),
        vec![
            Sample::new("(not 1)", "0"), 
            Sample::new("(not 0)", "1"),
            Sample::new("(not \"\")", "1"),
            Sample::new("(not \"foo\")", "0"),
            ],
    );
}