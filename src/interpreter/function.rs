//use crate::{FlError, Value};

use std::{fmt, sync::Arc};

use crate::interpreter::Scope;
use crate::interpreter::value::FlLazy;
use crate::{FlError, Position, Value, ValueType, ValueTypes};

pub trait Callable: Send + Sync {
    fn call(&self, scope: &Arc<dyn Scope>, parameters: &Vec<Value>) -> Result<Value, FlError>;

    /// Call as a method of `object` (a dict): arguments are evaluated in `object` and
    /// the body of the function runs on top of `object` instead of its defining scope.
    /// Callables which have no body of their own just do a normal call.
    fn call_bound(
        &self,
        object: &Arc<dyn Scope>,
        parameters: &Vec<Value>,
    ) -> Result<Value, FlError> {
        self.call(object, parameters)
    }
}

/// Closures (and function pointers) with the right signature are callables.
impl<F> Callable for F
where
    F: Fn(&Arc<dyn Scope>, &Vec<Value>) -> Result<Value, FlError> + Send + Sync,
{
    fn call(&self, scope: &Arc<dyn Scope>, parameters: &Vec<Value>) -> Result<Value, FlError> {
        self(scope, parameters)
    }
}

#[derive(Clone)]
pub struct Parameter {
    name: String,
    comment: String,
    types: ValueTypes,
    eager: bool,
}

impl Parameter {
    /// `types` is the set of value types this parameter accepts, a single
    /// [`ValueType`] or a [`ValueTypes`] (use `ValueTypes::ALL` for "anything").
    pub fn new(
        name: impl Into<String>,
        comment: impl Into<String>,
        types: impl Into<ValueTypes>,
        eager: bool,
    ) -> Self {
        Parameter {
            name: name.into(),
            comment: comment.into(),
            types: types.into(),
            eager: eager,
        }
    }

    /// `type_spec` is a String describing the parameter. One letter per type, with a special meaning for `E`
    /// * N: Nil
    /// * B: Boolean
    /// * I: Integer
    /// * R: Real
    /// * L: List
    /// * S: Symbol
    /// * T: Text
    /// * D: Dict
    /// * F: Function
    /// * E: Eager evaluation
    /// In case of no letter provided (except E), all types are allowed.
    /// Letters are case insensitive. An unknown letter is an error.
    pub fn new_from_spec(
        name: impl Into<String>,
        comment: impl Into<String>,
        type_spec: impl AsRef<str>,
    ) -> Result<Self, FlError> {
        let mut types = ValueTypes::NONE;
        let mut eager = false;
        for letter in type_spec.as_ref().chars() {
            let value_type = match letter.to_ascii_uppercase() {
                'N' => ValueType::Nil,
                'B' => ValueType::Boolean,
                'I' => ValueType::Integer,
                'R' => ValueType::Real,
                'L' => ValueType::List,
                'S' => ValueType::Symbol,
                'T' => ValueType::Text,
                'D' => ValueType::Dict,
                'F' => ValueType::Function,
                'E' => {
                    eager = true;
                    continue;
                }
                _ => {
                    return Err(FlError::new(format!(
                        "Unknown letter '{}' in parameter type spec",
                        letter
                    )));
                }
            };
            types = types | value_type;
        }
        if types == ValueTypes::NONE {
            types = ValueTypes::ALL;
        }
        Ok(Parameter::new(name, comment, types, eager))
    }

    pub fn name(&self) -> String {
        self.name.clone()
    }

    pub fn types(&self) -> ValueTypes {
        self.types
    }

    pub fn is_eager(&self) -> bool {
        self.eager
    }

    pub fn check(types: ValueTypes, name: &str, value: &Value) -> Result<(), FlError> {
        if types.contains(value.as_value_type()?) {
            Ok(())
        } else {
            let type_with_error = value.as_value_type();
            match type_with_error {
                Ok(value_type) => Err(FlError::new(format!(
                    "Variable {} expects {}, but got {:?}",
                    name, types, value_type
                ))),
                Err(error) => Err(FlError::new(format!(
                    "Variable {} expects {}, but got <error> ({})",
                    name,
                    types,
                    error.message()
                ))),
            }
        }
    }
}

/// An example call of a function: `expression` is evaluated and its result,
/// converted to a string, must be equal to `yields`.
pub struct Sample {
    pub position: Position,
    pub expression: String,
    pub yields: String,
}

impl Sample {
    #[track_caller]
    pub fn new(expression: impl Into<String>, yields: impl Into<String>) -> Self {
        let caller = std::panic::Location::caller();
        Sample {
            position: Position::new(
                Arc::new(String::from(caller.file())),
                Arc::new(String::new()),
                caller.line() as usize,
                caller.column() as usize,
            ),
            expression: expression.into(),
            yields: yields.into(),
        }
    }
}

pub struct FlFunction {
    position: Position,
    package: String,
    name: String,
    comment: String,
    parameters: Arc<Vec<Parameter>>,
    is_vararg: bool,
    callable: Box<dyn Callable>,
    samples: Vec<Sample>,
}

impl fmt::Display for FlFunction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "position: {}", self.position)?;
        writeln!(f, "package: {}", self.package)?;
        writeln!(f, "name: {}", self.name)?;
        writeln!(f, "comment: {}", self.comment)?;
        writeln!(f, "is_vararg: {}", self.is_vararg)?;
        writeln!(f, "parameters:")?;
        for p in self.parameters.iter() {
            writeln!(f, " {}", p.name)?;
            writeln!(f, "  {}", p.comment)?;
            writeln!(f, "  accepts: {}", p.types)?;
        }
        Ok(())
    }
}

impl fmt::Debug for FlFunction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FlFunction({})", self.name)
    }
}

impl FlFunction {
    pub fn new(
        position: Position,
        package: impl Into<String>,
        name: impl Into<String>,
        comment: impl Into<String>,
        parameters: Arc<Vec<Parameter>>,
        is_vararg: bool,
        callable: Box<dyn Callable>,
        samples: Vec<Sample>,
    ) -> Self {
        FlFunction {
            position,
            package: package.into(),
            name: name.into(),
            comment: comment.into(),
            parameters,
            is_vararg,
            callable,
            samples,
        }
    }

    pub fn position(&self) -> Position {
        self.position.clone()
    }

    pub fn package(&self) -> &str {
        &self.package
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn parameter_count(&self) -> usize {
        self.parameters.len()
    }

    pub fn is_vararg(&self) -> bool {
        self.is_vararg
    }

    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }

    #[track_caller]
    pub fn put_in_scope(
        scope: &dyn Scope,
        package: impl Into<String>,
        name: impl Into<String>,
        comment: impl Into<String>,
        parameters: Vec<Parameter>,
        is_vararg: bool,
        callable: Box<dyn Callable>,
        samples: Vec<Sample>,
    ) {
        let caller = std::panic::Location::caller();
        let position = Position::new(
            Arc::new(String::from(caller.file())),
            Arc::new(String::new()),
            caller.line() as usize,
            caller.column() as usize,
        );
        let name = name.into();
        let f = Self::new(
            position,
            package,
            name.clone(),
            comment,
            Arc::new(parameters),
            is_vararg,
            callable,
            samples,
        );
        scope
            .define(&name, ValueTypes::FUNCTION, Value::Function(Arc::new(f)))
            .unwrap();
    }

    /// Evaluate the eager arguments in `scope`, then call the function.
    /// Arguments of non-eager parameters are passed as they are. Arguments beyond
    /// the declared parameters (vararg) are evaluated when the last parameter
    /// is eager.
    pub fn evaluate_arguments_and_call(
        self: &Arc<Self>,
        scope: &Arc<dyn Scope>,
        arguments: Vec<Value>,
    ) -> Result<Value, FlError> {
        self.evaluate_arguments_and_call_with(scope, arguments, false)
    }

    /// Like `evaluate_arguments_and_call`, but as a method of the dict `object`:
    /// the arguments are evaluated in `object` and the function body sees `object`.
    pub fn evaluate_arguments_and_call_bound(
        self: &Arc<Self>,
        object: &Arc<dyn Scope>,
        arguments: Vec<Value>,
    ) -> Result<Value, FlError> {
        self.evaluate_arguments_and_call_with(object, arguments, true)
    }

    fn evaluate_arguments_and_call_with(
        self: &Arc<Self>,
        scope: &Arc<dyn Scope>,
        arguments: Vec<Value>,
        bound: bool,
    ) -> Result<Value, FlError> {
        let mut parameters = Vec::with_capacity(arguments.len());
        for (i, argument) in arguments.into_iter().enumerate() {
            let eager = self
                .parameters
                .get(i)
                .or(self.parameters.last())
                .map_or(false, |p| p.eager);
            parameters.push(if eager {
                argument.evaluate(scope)?
            } else {
                argument
            });
        }
        self.call_with(scope, parameters, bound)
    }

    pub fn make_lazy(
        value: Value,
        types: ValueTypes,
        name: String,
        scope: &Arc<dyn Scope>,
    ) -> Value {
        match value {
            Value::Lazy(lazy) => Value::Lazy(lazy),
            v if v.evaluates_to_self() => v,
            v => Value::Lazy(FlLazy::new(v, types, name, scope.clone())),
        }
    }

    fn create_curry_function(
        self: &Arc<Self>,
        scope: &Arc<dyn Scope>,
        parameters: Vec<Value>,
        expected: usize,
    ) -> Result<Value, FlError> {
        let missing = expected - parameters.len();
        // The specs of the parameters not yet given. For a vararg function this includes
        // the vararg parameter, so the curried function is still a valid vararg function.
        let missing_parameters: Vec<Parameter> = self.parameters[parameters.len()..].to_vec();

        // The arguments already given: eager ones are already evaluated, all others become lazy.
        let given_arguments: Vec<Value> = parameters
            .iter()
            .zip(self.parameters.iter())
            .map(|(value, spec)| {
                if spec.eager {
                    value.clone()
                } else {
                    Self::make_lazy(value.clone(), spec.types, spec.name.clone(), scope)
                }
            })
            .collect();

        let function = Arc::clone(self);
        Ok(Value::Function(Arc::new(Self::new(
            self.position.clone(),
            self.package.clone(),
            format!("{}-curry-{}", self.name, missing),
            self.comment.clone(),
            Arc::new(missing_parameters),
            self.is_vararg,
            Box::new(move |scope: &Arc<dyn Scope>, p: &Vec<Value>| {
                // The given arguments come first, followed by the ones of this call.
                let mut all = given_arguments.clone();
                all.extend(p.iter().cloned());
                function.call(scope, all)
            }),
            Vec::new(),
        ))))
    }

    pub fn call(
        self: &Arc<Self>,
        scope: &Arc<dyn Scope>,
        parameters: Vec<Value>,
    ) -> Result<Value, FlError> {
        self.call_with(scope, parameters, false)
    }

    /// `bound`: `scope` is the dict the function is called on, see `Callable::call_bound`.
    /// (A curried function, created when too few parameters are given, is not bound.)
    fn call_with(
        self: &Arc<Self>,
        scope: &Arc<dyn Scope>,
        parameters: Vec<Value>,
        bound: bool,
    ) -> Result<Value, FlError> {
        let invoke = |parameters: &Vec<Value>| {
            if bound {
                self.callable.call_bound(scope, parameters)
            } else {
                self.callable.call(scope, parameters)
            }
        };
        // Can not underflow: vararg only possible if there is at least one parameter.
        let expected = if self.is_vararg {
            self.parameters.len() - 1
        } else {
            self.parameters.len()
        };
        let given = parameters.len();
        // Extra (vararg) parameters beyond the declared ones are not checked.
        for (parameter, value) in self.parameters.iter().zip(&parameters) {
            if parameter.eager {
                // Lazy parameters are not checked (yet), check deferred to evaluation
                Parameter::check(parameter.types, &parameter.name, value)?;
            }
        }
        if given == expected {
            invoke(&parameters)
        } else if given < expected {
            self.create_curry_function(scope, parameters, expected)
        } else {
            if self.is_vararg {
                invoke(&parameters)
            } else {
                Err(FlError::new(format!(
                    "Function {} expects {} paramaters, but is called with {}",
                    self.name, expected, given
                )))
            }
        }
    }
}

/// Evaluate `value` and return the integer it evaluates to. Any other result is an error.
pub fn evaluate_to_integer(scope: &Arc<dyn Scope>, value: Value) -> Result<i64, FlError> {
    match value.evaluate(scope)? {
        Value::Integer(i) => Ok(i),
        other => Err(FlError::new(format!("expected integer, got {:?}", other))),
    }
}

/// Evaluate `value` and return the float it evaluates to. Any other result is an error.
pub fn evaluate_to_float(scope: &Arc<dyn Scope>, value: Value) -> Result<f64, FlError> {
    match value.evaluate(scope)? {
        Value::Real(f) => Ok(f),
        other => Err(FlError::new(format!("expected integer, got {:?}", other))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ValueType;
    use crate::interpreter::Symbol;
    use crate::interpreter::scope::MapScope;
    use std::sync::Arc;

    struct First;

    impl Callable for First {
        fn call(&self, _scope: &Arc<dyn Scope>, parameters: &Vec<Value>) -> Result<Value, FlError> {
            Ok(parameters[0].clone())
        }
    }

    fn function(is_vararg: bool) -> Arc<FlFunction> {
        Arc::new(FlFunction::new(
            Position::anonymous_start(),
            "some package",
            "first",
            "returns first parameter",
            Arc::new(vec![Parameter::new(
                "a",
                "the value",
                ValueTypes::ALL,
                true,
            )]),
            is_vararg,
            Box::new(First),
            Vec::new(),
        ))
    }

    #[test]
    fn new_and_call() {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));

        let result = function(false).call(&scope, vec![Value::Integer(7)]);

        assert_eq!(Ok(Value::Integer(7)), result);
    }

    #[test]
    fn too_few_parameters_create_a_curried_function() {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));
        let subtract = Arc::new(FlFunction::new(
            Position::anonymous_start(),
            "p",
            "subtract",
            "",
            Arc::new(vec![
                Parameter::new("a", "", ValueTypes::ALL, true),
                Parameter::new("b", "", ValueTypes::ALL, true),
            ]),
            false,
            Box::new(
                |_scope: &Arc<dyn Scope>, p: &Vec<Value>| match (&p[0], &p[1]) {
                    (Value::Integer(a), Value::Integer(b)) => Ok(Value::Integer(a - b)),
                    _ => Err(FlError::new("integers expected")),
                },
            ),
            Vec::new(),
        ));

        let curried = subtract.call(&scope, vec![Value::Integer(10)]).unwrap();
        let Value::Function(curried) = curried else {
            panic!("expected a function")
        };
        let result = curried.call(&scope, vec![Value::Integer(3)]);

        assert_eq!(Ok(Value::Integer(7)), result);
    }

    #[test]
    fn too_many_parameters_without_vararg_is_error() {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));

        let result = function(false).call(&scope, vec![Value::Integer(1), Value::Integer(2)]);

        assert!(result.is_err());
    }

    #[test]
    fn too_many_parameters_with_vararg_is_ok() {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));

        let result = function(true).call(&scope, vec![Value::Integer(1), Value::Integer(2)]);

        assert_eq!(Ok(Value::Integer(1)), result);
    }

    #[test]
    fn closure_as_callable_doubles_numbers() {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));
        let multiply_by_2 = Arc::new(FlFunction::new(
            Position::anonymous_start(),
            "some package",
            "multiply_by_2",
            "multiplies a number by 2",
            Arc::new(vec![Parameter::new(
                "n",
                "an integer or a float",
                ValueTypes::NUMBER,
                true,
            )]),
            false,
            Box::new(
                |_scope: &Arc<dyn Scope>, parameters: &Vec<Value>| match &parameters[0] {
                    Value::Integer(i) => Ok(Value::Integer(i * 2)),
                    Value::Real(f) => Ok(Value::Real(f * 2.0)),
                    other => Err(FlError::new(format!(
                        "expected integer or float, got {:?}",
                        other
                    ))),
                },
            ),
            Vec::new(),
        ));

        assert_eq!(
            Ok(Value::Integer(42)),
            multiply_by_2.call(&scope, vec![Value::Integer(21)])
        );
        assert_eq!(
            Ok(Value::Real(3.0)),
            multiply_by_2.call(&scope, vec![Value::Real(1.5)])
        );
        assert!(
            multiply_by_2
                .call(&scope, vec![Value::Text(Arc::from("x"))])
                .is_err()
        );
        assert!(multiply_by_2.call(&scope, vec![Value::Nil]).is_err());
    }

    #[test]
    fn evaluate_to_integer_accepts_integers_and_symbols_bound_to_integers() {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));
        let _ = scope.define("a", ValueTypes::NUMBER, Value::Integer(5));

        assert_eq!(Ok(7), evaluate_to_integer(&scope, Value::Integer(7)));
        assert_eq!(
            Ok(5),
            evaluate_to_integer(&scope, Value::Symbol(Symbol::new("a", None, None)))
        );
    }

    #[test]
    fn evaluate_to_integer_rejects_other_values() {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));

        assert!(evaluate_to_integer(&scope, Value::Real(1.0)).is_err());
        assert!(evaluate_to_integer(&scope, Value::Nil).is_err());
    }

    #[test]
    fn parameter_types_are_checked_before_the_callable_runs() {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));
        let text_only = Arc::new(FlFunction::new(
            Position::anonymous_start(),
            "some package",
            "length",
            "never called with wrong types",
            Arc::new(vec![Parameter::new("s", "a text", ValueType::Text, true)]),
            false,
            Box::new(
                |_scope: &Arc<dyn Scope>, _parameters: &Vec<Value>| -> Result<Value, FlError> {
                    Ok(Value::Nil)
                },
            ),
            Vec::new(),
        ));

        assert_eq!(
            Ok(Value::Nil),
            text_only.call(&scope, vec![Value::Text(Arc::from("x"))])
        );
        let error = text_only.call(&scope, vec![Value::Integer(1)]).unwrap_err();
        assert_eq!(
            FlError::new("Variable s expects Text, but got Integer"),
            error
        );
    }

    #[test]
    fn vararg_parameters_beyond_declared_ones_are_not_checked() {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));
        let function = Arc::new(FlFunction::new(
            Position::anonymous_start(),
            "p",
            "f",
            "",
            Arc::new(vec![Parameter::new(
                "n",
                "a number",
                ValueTypes::NUMBER,
                true,
            )]),
            true,
            Box::new(|_scope: &Arc<dyn Scope>, parameters: &Vec<Value>| Ok(parameters[0].clone())),
            Vec::new(),
        ));

        let result = function.call(&scope, vec![Value::Integer(1), Value::Nil]);

        assert_eq!(Ok(Value::Integer(1)), result);
    }

    #[test]
    fn new_from_spec_parses_types_and_eager() {
        let p = Parameter::new_from_spec("p", "", "IRE").unwrap();
        assert_eq!(ValueTypes::NUMBER, p.types);
        assert!(p.eager);

        let p = Parameter::new_from_spec("p", "", "NLSTDF").unwrap();
        assert_eq!(
            ValueType::Nil
                | ValueType::List
                | ValueType::Symbol
                | ValueType::Text
                | ValueType::Dict
                | ValueType::Function,
            p.types
        );
        assert!(!p.eager);
    }

    #[test]
    fn new_from_spec_ignores_case() {
        let p = Parameter::new_from_spec("p", "", "irE").unwrap();
        assert_eq!(ValueTypes::NUMBER, p.types);
        assert!(p.eager);
    }

    #[test]
    fn new_from_spec_without_type_letters_accepts_everything() {
        assert_eq!(
            ValueTypes::ALL,
            Parameter::new_from_spec("p", "", "").unwrap().types
        );

        let p = Parameter::new_from_spec("p", "", "e").unwrap();
        assert_eq!(ValueTypes::ALL, p.types);
        assert!(p.eager);
    }

    #[test]
    fn new_from_spec_rejects_unknown_letters() {
        let error = Parameter::new_from_spec("p", "", "IX").err().unwrap();
        assert_eq!(
            FlError::new("Unknown letter 'X' in parameter type spec"),
            error
        );
    }

    #[test]
    fn flfunction_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<FlFunction>();
    }
}
