use std::sync::Arc;
use crate::interpreter::function::{Parameter, Sample};
use crate::{Value, interpreter::{FlFunction, Scope}};


pub fn add_dict_functions(scope: &dyn Scope) {
    FlFunction::put_in_scope(
        &*scope,
        "dict",
        "name",
        "comment.",
        vec![Parameter::new_from_spec("value", "Values to add", "EID").unwrap()],
        true,
        Box::new(|_scope: &Arc<dyn Scope>, _p: &Vec<Value>| todo!("...")),
        vec![Sample::new("(+ 1 2)", "3"), Sample::new("(+ 42)", "42")],
    );
}
