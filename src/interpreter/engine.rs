use std::sync::Arc;

use crate::interpreter::function::Sample;
use crate::interpreter::lambda;
use crate::interpreter::scope::MapScope;
use crate::interpreter::{FlFunction, Parameter, Scope};
use crate::list::list_functions_scope_filler;
use crate::stdlib::{assignment, comparison, dict, file_io, json, loops, string_functions};
use crate::{FlError, Value, ValueTypes};
use crate::{parser::Parser, stdlib::arithmetic, stdlib::logic, stdlib::control_structures};

pub struct Engine {
    pub scope: Arc<dyn Scope>,
}

impl Engine {
    pub fn new() -> Engine {
        let global = Arc::new(MapScope::new(None));
        global.define("nil", ValueTypes::NIL, Value::Nil).unwrap();

        FlFunction::put_in_scope(
            &*global,
            "fl",
            "quote",
            "Return the parameter without evaluation.",
            vec![Parameter::new_from_spec("value", "Any value", "").unwrap()],
            false,
            Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
                match &p[0] {
                    Value::Parameter(p) => p.quote(scope),
                    Value::Lazy(lazy) => Ok(lazy.original_expression()),
                    x => Ok(x.clone()),
                }
            }),
            vec![Sample::new("(quote (1 2 3))", "(1 2 3)")],
        );

        list_functions_scope_filler::add_list_functions(global.as_ref());
        arithmetic::add_arithmetic_functions(global.as_ref());
        comparison::add_comparison_functions(global.as_ref());
        logic::add_logic_functions(global.as_ref());
        control_structures::add_control_structures_functions(global.as_ref());
        lambda::add_lambda_functions(global.as_ref());
        assignment::add_assignment_functions(global.as_ref());
        dict::add_dict_functions(global.as_ref());
        loops::add_loop_functions(global.as_ref());
        loops::add_list_loop_functions(global.as_ref());
        file_io::add_file_io_functions(global.as_ref());
        string_functions::add_string_functions(global.as_ref());
        json::add_json_functions(global.as_ref());

        Engine { scope: global }
    }

    pub fn evaluate(&self, expression: Value) -> Result<Value, FlError> {
        expression.evaluate(&self.scope)
    }

    pub fn evaluate_string_in_scope(&self, scope: &Arc<dyn Scope>, code: impl Into<String>) -> Vec<Result<Value, FlError>> {
        let mut results = Vec::new();
        for value_or_error in Parser::parser_from_string(&code.into()) {
            match value_or_error {
                Ok(v) => results.push(v.evaluate(scope)),
                e => results.push(e),
            }
        }
        results
    }

    pub fn evaluate_string(&self, code: impl Into<String>) -> Vec<Result<Value, FlError>> {
        self.evaluate_string_in_scope(&self.scope, code)
    }

    pub fn evaluate_to_boolean(p: &Value, scope:&Arc<dyn Scope>) -> Result<bool, FlError> {
        match p {
            Value::Nil => Ok(false),
            Value::Boolean(b) => Ok(*b),
            Value::Integer(i) => Ok(*i != 0),
            Value::Real(f) => Ok(*f != 0.0),
            Value::List(list) => Ok(!list.is_empty()),
            Value::Symbol(_symbol) => Ok(true),
            Value::Text(s) => Ok(s.len() != 0),
            Value::Dict(d) => Ok(d.number_of_entries() != 0),
            Value::Function(_fl_function) => Ok(true),
            Value::Lazy(l) => Self::evaluate_to_boolean(&l.evaluate()?, scope),
            Value::Parameter(p) => Self::evaluate_to_boolean(&p.evaluate(scope)?, scope),
        }
    }
}

/// Parses the `yields` of an error sample: `Error: message` (id 0)
/// or `Error(id): message`.
#[cfg(test)]
fn expected_error(yields: &str) -> Option<(i64, &str)> {
    if let Some(message) = yields.strip_prefix("Error: ") {
        return Some((0, message));
    }
    let rest = yields.strip_prefix("Error(")?;
    let (id, message) = rest.split_once("): ")?;
    Some((id.parse().ok()?, message))
}

#[cfg(test)]
mod tests {
    use std::assert_eq;

    use crate::interpreter::scope::MapScope;
    use crate::interpreter::{Engine, Scope};
    use std::sync::Arc;
    use crate::{FlError, Value};

    #[test]
    fn evaluate_string_with_two_expressions() {
        let engine = Engine::new();
        let results = engine.evaluate_string("'(1 2 3) (first '(4 5 6))");
        assert_eq!(2, results.len());
        assert_eq!("(1 2 3)", results[0].as_ref().unwrap().to_string());
        assert_eq!("4", results[1].as_ref().unwrap().to_string());
    }

    /// Get all entries from the global scope. For all entries containing a functions,
    /// iterate over the samples. Evaluate the expression, check it returns one result.
    /// If yields starts with "Error: ", the result must be an FlError whose message
    /// equals the text after the prefix. Otherwise the result must not be Err; convert
    /// the value to string and compare it with yields in the sample entry.
    #[test]
    fn run_and_check_samples_from_all_functions() {
        let engine = Engine::new();
        let mut failures = Vec::new();
        let mut sample_count = 0;

        for entry in engine.scope.entries() {
            let Value::Function(function) = &entry.value else {
                continue;
            };
            let name = format!("{}::{}", function.package(), function.name());
            for sample in function.samples() {
                // Fresh child scope per sample, so samples like (def a 42) don't leak.
                let scope_per_sample: Arc<dyn Scope> = Arc::new(MapScope::new(Some(engine.scope.clone())));
                sample_count += 1;
                let mut results = engine.evaluate_string_in_scope(&scope_per_sample, sample.expression.as_str());
                if results.len() != 1 {
                    failures.push(format!(
                        "{}: {}: \"{}\" returned {} results instead of one",
                        sample.position,
                        name,
                        sample.expression,
                        results.len()
                    ));
                    continue;
                }
                let result = results.remove(0);
                if let Some((expected_id, expected_message)) = super::expected_error(&sample.yields) {
                    // FlError equality compares message and id, not the position.
                    match result {
                        Err(e) if e == FlError::new_with_id(expected_message, expected_id) => {}
                        Err(e) => failures.push(format!(
                            "{}: {}: \"{}\" failed with \"{}\", expected error \"{}\"",
                            sample.position, name, sample.expression, e, expected_message
                        )),
                        Ok(value) => failures.push(format!(
                            "{}: {}: \"{}\" yields \"{}\", expected error \"{}\"",
                            sample.position, name, sample.expression, value, expected_message
                        )),
                    }
                    continue;
                }
                match result {
                    Ok(value) if value.to_string() == sample.yields => {}
                    Ok(value) => failures.push(format!(
                        "{}: {}: \"{}\" yields \"{}\", expected \"{}\"",
                        sample.position, name, sample.expression, value, sample.yields
                    )),
                    Err(e) => failures.push(format!(
                        "{}: {}: \"{}\" failed: {:?}",
                        sample.position, name, sample.expression, e
                    )),
                }
            }
        }

        assert!(sample_count > 0, "no samples found in any function");
        assert!(
            failures.is_empty(),
            "{} of {} samples failed:\n{}\n",
            failures.len(),
            sample_count,
            failures.join("\n")
        );
    }
}
