use std::format;
use std::sync::Mutex;
use std::{fmt, sync::Arc};

use crate::{FlError, Position};
use crate::interpreter::lambda::ParameterPlaceholder;
use crate::interpreter::scope::MapScope;
use crate::interpreter::{FlFunction, Parameter, Scope, Symbol};
use crate::list::FlList;

pub struct LazyContent {
    pub scope: Arc<dyn Scope>,
    lazy: Value,
    types: ValueTypes,
    name: String,
    evaluated: Option<Result<Value, FlError>>,
}

pub struct FlLazy {
    pub content: Mutex<LazyContent>,
}

impl fmt::Debug for FlLazy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FlLazy").finish_non_exhaustive()
    }
}

impl FlLazy {
    pub fn new(lazy: Value, types: ValueTypes, name: String, scope: Arc<dyn Scope>) -> Arc<FlLazy> {
        match lazy {
            Value::Lazy(l) => l.clone(),
            _ => Arc::new(FlLazy {
                content: Mutex::new(LazyContent {
                    scope,
                    lazy,
                    types,
                    name,
                    evaluated: Option::None,
                }),
            }),
        }
    }

    /// Wrap an already evaluated value, so it is not evaluated again. Lazy values and
    /// values evaluating to themselves are returned unchanged.
    pub fn new_evaluated(value: Value, types: ValueTypes, name: String, scope: Arc<dyn Scope>) -> Value {
        match value {
            Value::Lazy(_) => value,
            v if v.evaluates_to_self() => v,
            v => Value::Lazy(Arc::new(FlLazy {
                content: Mutex::new(LazyContent {
                    scope,
                    lazy: v.clone(),
                    types,
                    name,
                    evaluated: Some(Ok(v)),
                }),
            })),
        }
    }

    pub fn evaluate(&self) -> Result<Value, FlError> {
        let mut content = self.content.lock().expect("mutex is poisoned");
        match &content.evaluated {
            Some(e) => e.clone(),
            None => {
                let result = content.lazy.evaluate(&content.scope).and_then(|v| {
                    Parameter::check(content.types, &content.name, &v)?;
                    Ok(v)
                });
                content.evaluated = Some(result.clone());
                result
            }
        }
    }

    pub fn original_expression(&self) -> Value {
        let content = self.content.lock().expect("mutex is poisoned");
        content.lazy.clone()
    }
}

#[derive(Debug)]
pub enum Value {
    Nil,
    Boolean(bool),
    Integer(i64),
    Real(f64),
    List(FlList),
    Symbol(Symbol),
    Text(Arc<str>),
    Dict(Arc<MapScope>),
    Function(Arc<FlFunction>),
    Lazy(Arc<FlLazy>),
    Parameter(Arc<ParameterPlaceholder>),
}

impl Clone for Value {
    fn clone(&self) -> Self {
        match self {
            Self::Nil => Self::Nil,
            Self::Boolean(b) => Self::Boolean(*b),
            Self::Integer(i) => Self::Integer(*i),
            Self::Real(f) => Self::Real(*f),
            Self::Symbol(s) => Self::Symbol(s.clone()),
            Self::Text(s) => Self::Text(s.clone()),
            Self::List(list) => Self::List(list.clone()),
            Self::Dict(d) => Self::Dict(d.clone()),
            Self::Function(f) => Self::Function(f.clone()),
            Self::Lazy(l) => Self::Lazy(l.clone()),
            Self::Parameter(p) => Self::Parameter(p.clone()),
        }
    }
}

/// The variants of [`Value`] without their payload. Use it to name a variant
/// (e.g. as a function argument) without having a value of that variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValueType {
    Nil,
    Boolean,
    Integer,
    Real,
    List,
    Symbol,
    Text,
    Dict,
    Function,
}

impl ValueType {
    /// All types, in declaration order.
    pub const ALL: [ValueType; 9] = [
        ValueType::Nil,
        ValueType::Boolean,
        ValueType::Integer,
        ValueType::Real,
        ValueType::List,
        ValueType::Symbol,
        ValueType::Text,
        ValueType::Dict,
        ValueType::Function,
    ];
}

// ValueTypes stores one bit per type in a u16.
const _: () = assert!(ValueType::Function as u16 <= 15);

/// A set of [`ValueType`]s, stored as a bit set in one integer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ValueTypes(u16);

impl ValueTypes {
    pub const NONE: ValueTypes = ValueTypes(0);
    pub const ALL: ValueTypes = ValueTypes((1 << (ValueType::Function as u16 + 1)) - 1);

    pub const NIL: ValueTypes = ValueTypes::single(ValueType::Nil);
    pub const BOOLEAN: ValueTypes = ValueTypes::single(ValueType::Boolean);
    pub const INTEGER: ValueTypes = ValueTypes::single(ValueType::Integer);
    pub const REAL: ValueTypes = ValueTypes::single(ValueType::Real);
    /// Integer or Real.
    pub const NUMBER: ValueTypes =
        ValueTypes::single(ValueType::Integer).union(ValueTypes::single(ValueType::Real));
    pub const LIST: ValueTypes = ValueTypes::single(ValueType::List);
    pub const SYMBOL: ValueTypes = ValueTypes::single(ValueType::Symbol);
    pub const TEXT: ValueTypes = ValueTypes::single(ValueType::Text);
    pub const DICT: ValueTypes = ValueTypes::single(ValueType::Dict);
    pub const FUNCTION: ValueTypes = ValueTypes::single(ValueType::Function);

    pub const fn single(vt: ValueType) -> ValueTypes {
        ValueTypes(1 << vt as u16)
    }

    pub const fn union(self, other: ValueTypes) -> ValueTypes {
        ValueTypes(self.0 | other.0)
    }

    pub const fn contains(self, vt: ValueType) -> bool {
        self.0 & (1 << vt as u16) != 0
    }
}

impl From<ValueType> for ValueTypes {
    fn from(vt: ValueType) -> ValueTypes {
        ValueTypes::single(vt)
    }
}

/// `ValueType::Integer | ValueType::Real`
impl std::ops::BitOr for ValueType {
    type Output = ValueTypes;

    fn bitor(self, other: ValueType) -> ValueTypes {
        ValueTypes::single(self).union(ValueTypes::single(other))
    }
}

/// `ValueTypes::NUMBER | ValueType::Text`
impl std::ops::BitOr<ValueType> for ValueTypes {
    type Output = ValueTypes;

    fn bitor(self, other: ValueType) -> ValueTypes {
        self.union(ValueTypes::single(other))
    }
}

impl std::ops::BitOr for ValueTypes {
    type Output = ValueTypes;

    fn bitor(self, other: ValueTypes) -> ValueTypes {
        self.union(other)
    }
}

/// Lists the types, e.g. "Integer or Real".
impl fmt::Display for ValueTypes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for vt in ValueType::ALL.iter().filter(|k| self.contains(**k)) {
            if !first {
                write!(f, " or ")?;
            }
            write!(f, "{:?}", vt)?;
            first = false;
        }
        if first {
            write!(f, "nothing")?;
        }
        Ok(())
    }
}

/// Does only work for "simple" types: Nil, Boolean, Integer, Real, Text, Symbol, Function.
/// All others are always considered as not equal.
impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Nil, Value::Nil) => true,
            (Value::Boolean(s), Value::Boolean(o)) => s == o,
            (Value::Integer(s), Value::Integer(o)) => s == o,
            (Value::Real(s), Value::Real(o)) => s == o,
            (Value::Text(s), Value::Text(o)) => s == o,
            (Value::Symbol(s), Value::Symbol(o)) => s == o,
            (Value::Function(s), Value::Function(o)) => Arc::ptr_eq(s, o),
            _ => false,
        }
    }
}

impl Value {
    pub fn evaluates_to_self(&self) -> bool {
        match self {
            Value::Nil => true,
            Value::Boolean(_) => true,
            Value::Integer(_) => true,
            Value::Real(_) => true,
            Value::List(_) => false,
            Value::Symbol(_) => false,
            Value::Text(_) => true,
            Value::Dict(_) => true,
            Value::Function(_) => true,
            Value::Lazy(_) => false,
            Value::Parameter(_) => false,
        }
    }

    pub fn as_value_type(&self) -> Result<ValueType, FlError> {
        match self {
            Value::Nil => Ok(ValueType::Nil),
            Value::Boolean(_) => Ok(ValueType::Boolean),
            Value::Integer(_) => Ok(ValueType::Integer),
            Value::Real(_) => Ok(ValueType::Real),
            Value::List(_) => Ok(ValueType::List),
            Value::Symbol(..) => Ok(ValueType::Symbol),
            Value::Text(_) => Ok(ValueType::Text),
            Value::Dict(_) => Ok(ValueType::Dict),
            Value::Function(_) => Ok(ValueType::Function),
            Value::Lazy(l) => l.evaluate()?.as_value_type(),
            Value::Parameter(_p) => Err(FlError::new("Can't determine type of parameter.")),
        }
    }

    pub fn as_boolean(&self) -> Result<bool, FlError> {
        match self {
            Value::Boolean(b) => Ok(*b),
            _ => Err(FlError::new(format!("Not a boolean: {:?}", self))),
        }
    }

    pub fn as_integer(&self) -> Result<i64, FlError> {
        match self {
            Value::Integer(i) => Ok(*i),
            _ => Err(FlError::new(format!("Not an integer: {:?}", self))),
        }
    }

    pub fn real(&self) -> Result<f64, FlError> {
        match self {
            Value::Real(f) => Ok(*f),
            _ => Err(FlError::new(format!("Not a real: {:?}", self))),
        }
    }

    pub fn as_list(&self) -> Result<FlList, FlError> {
        match self {
            Value::List(l) => Ok(l.clone()),
            _ => Err(FlError::new(format!("Not a list: {:?}", self))),
        }
    }

    pub fn as_symbol(&self) -> Result<Symbol, FlError> {
        match self {
            Value::Symbol(s) => Ok(s.clone()),
            _ => Err(FlError::new(format!("Not a symbol: {:?}", self))),
        }
    }

    pub fn as_text(&self) -> Result<Arc<str>, FlError> {
        match self {
            Value::Text(t) => Ok(t.clone()),
            _ => Err(FlError::new(format!("Not a string: {:?}", self))),
        }
    }

    pub fn as_dict(&self) -> Result<Arc<MapScope>, FlError> {
        match self {
            Value::Dict(d) => Ok(d.clone()),
            _ => Err(FlError::new(format!("Not a dict: {:?}", self))),
        }
    }

    pub fn as_function(&self) -> Result<Arc<FlFunction>, FlError> {
        match self {
            Value::Function(f) => Ok(f.clone()),
            _ => Err(FlError::new(format!("Not a function: {:?}", self))),
        }
    }

    pub fn as_identifier(&self) -> Result<String, FlError> {
        match self {
            Value::Symbol(symbol) => Ok(String::from(symbol.name())),
            Value::Text(text) => Ok(text.to_string()),
            Value::Lazy(fl_lazy) => {
                let original = fl_lazy.original_expression();
                match original {
                    Value::Symbol(symbol) => Ok(String::from(symbol.name())),
                    Value::Text(text) => Ok(text.to_string()),
                    _ => fl_lazy.evaluate()?.as_identifier(),
                }
            }
            Value::Parameter(key) => Ok(String::from(key.symbol.name())),
            _ => Err(FlError::new(format!(
                "Can't convert to identifier: {:?}",
                self
            ))),
        }
    }

    pub fn evaluate(&self, scope: &Arc<dyn Scope>) -> Result<Value, FlError> {
        match self {
            Value::List(list) => Self::evaluate_list(scope, list),
            Value::Symbol(s) => Ok(scope.get(s.name())),
            Value::Parameter(p) => p.evaluate(scope),
            Value::Lazy(l) => l.evaluate(),
            // Nil, Integer, Real, Text, Function: just clone
            _ => Ok(self.clone()),
        }
    }

    /// If list is empty: FlError, empty list can't be evaluated.
    /// Otherwise: Evaluate first element. If it is not a Function: FlError.
    /// Call the function with the remaining list elements as parameters.
    /// But only if the number of parameters matches. It can be larger then
    /// the specified number in case the function is variable parameter list capable.
    fn evaluate_list(scope: &Arc<dyn Scope>, list: &FlList) -> Result<Value, FlError> {
        let mut elements = list.into_iter();
        let first = elements
            .next()
            .ok_or_else(|| FlError::new("Can't evaluate an empty list"))?;

        let position = match first.clone() {
            Value::Symbol(s) => s.position().map(|p| p.with_function(s.name())),
            _ => None,
        };

        match first.evaluate(scope)? {
            Value::Dict(dict) => Self::add_call_position(
                Self::evaluate_dict(&dict, elements.collect()),
                position,
            ),
            Value::Function(function) => Self::add_call_position(
                function.evaluate_arguments_and_call(scope, elements.collect()),
                position,
            ),
            other => {
                let error = FlError::new(format!(
                    "First element of a list must evaluate to a Function, but got {:?}",
                    other.as_value_type()
                ));
                Err(match position {
                    Some(position) => error.with_position(position),
                    None => error,
                })
            }
        }
    }

    /// On error, wrap it with the position of the call (if known), so the call
    /// becomes part of the stack trace.
    fn add_call_position(
        result: Result<Value, FlError>,
        position: Option<Position>,
    ) -> Result<Value, FlError> {
        result.map_err(|error| match position {
            Some(position) => {
                let (message, id) = (error.message.clone(), error.id());
                if error.position.line() > 0 && error.position.column() > 0 {
                    FlError::with_cause_and_id(message, error, id).with_position(position)
                } else {
                    FlError::new_with_id(message, id).with_position(position)
                }
            }
            None => error,
        })
    }

    /// The list started with an expression evaluating to a dict: The first of the
    /// remaining elements is evaluated within the dict and must evaluate to a Function.
    /// The function is called with the other elements as parameters, in the scope of the dict.
    fn evaluate_dict(dict: &Arc<MapScope>, mut elements: Vec<Value>) -> Result<Value, FlError> {
        let dict_scope: Arc<dyn Scope> = dict.clone();
        if elements.is_empty() {
            return Err(FlError::new(
                "A dict at the start of a list must be followed by a function",
            ));
        }
        let function_expression = elements.remove(0);
        match function_expression.evaluate(&dict_scope)? {
            Value::Function(function) => function.evaluate_arguments_and_call_bound(&dict_scope, elements),
            other => Err(FlError::new(format!(
                "Second element of a list starting with a dict must evaluate to a Function, but got {:?}",
                other.as_value_type()
            ))),
        }
    }

    fn fmt_list(f: &mut fmt::Formatter<'_>, list: &FlList) -> fmt::Result {
        write!(f, "(")?;
        for (i, element) in list.into_iter().enumerate() {
            if i > 0 {
                write!(f, " ")?;
            }
            write!(f, "{}", element)?;
        }
        write!(f, ")")
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Nil => write!(f, "nil")?,
            Value::Boolean(b) => write!(f, "{}", b)?,
            Value::Integer(i) => write!(f, "{}", i)?,
            Value::Real(d) => write!(f, "{}", d)?,
            Value::List(list) => Value::fmt_list(f, list)?,
            Value::Symbol(symbol) => write!(f, "{}", symbol.name())?,
            Value::Text(text) => write!(f, "\"{}\"", text)?,
            Value::Dict(dict) =>  write!(f, "<dict with {} entries>", dict.number_of_entries())?,
            Value::Function(function) => write!(f, "<function {}>", function.name())?,
            Value::Lazy(l) => write!(f, "{}", l.original_expression())?,
            Value::Parameter(p) => write!(f, "<parameter {}>", p.symbol.name())?,
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Position;
    use crate::interpreter::function::Parameter;
    use crate::interpreter::scope::MapScope;

    fn symbol(name: &str) -> Value {
        Value::Symbol(Symbol::new(name, None, None))
    }

    #[test]
    fn new_evaluated_of_simple_value_is_unchanged() {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));
        let result = FlLazy::new_evaluated(Value::Integer(42), ValueTypes::ALL, "x".into(), scope);
        assert!(matches!(result, Value::Integer(42)));
    }

    #[test]
    fn new_evaluated_of_list_is_not_evaluated_again() {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));
        // An empty list can not be evaluated, so this would fail if it were evaluated.
        let result = FlLazy::new_evaluated(
            Value::List(FlList::empty()),
            ValueTypes::ALL,
            "x".into(),
            scope.clone(),
        );
        assert!(matches!(result, Value::Lazy(_)));
        assert!(matches!(result.evaluate(&scope), Ok(Value::List(_))));
    }

    #[test]
    fn value_types_contains() {
        assert!(ValueTypes::NUMBER.contains(ValueType::Integer));
        assert!(ValueTypes::NUMBER.contains(ValueType::Real));
        assert!(!ValueTypes::NUMBER.contains(ValueType::Text));
        assert!(!ValueTypes::NONE.contains(ValueType::Nil));
        for vt in ValueType::ALL {
            assert!(ValueTypes::ALL.contains(vt));
            assert!(ValueTypes::single(vt).contains(vt));
        }
    }

    #[test]
    fn value_types_combine() {
        let text_or_symbol = ValueType::Text | ValueType::Symbol;
        assert!(text_or_symbol.contains(ValueType::Text));
        assert!(text_or_symbol.contains(ValueType::Symbol));
        assert!(!text_or_symbol.contains(ValueType::Integer));
        assert_eq!(ValueTypes::NUMBER, ValueType::Integer | ValueType::Real);
        assert!((ValueTypes::NUMBER | ValueType::Text).contains(ValueType::Text));
        assert_eq!(ValueTypes::ALL, ValueTypes::NUMBER | ValueTypes::ALL);
    }

    #[test]
    fn value_typess_display() {
        assert_eq!("Integer or Real", ValueTypes::NUMBER.to_string());
        assert_eq!("Text", ValueTypes::single(ValueType::Text).to_string());
        assert_eq!("nothing", ValueTypes::NONE.to_string());
    }

    #[test]
    fn type_names_the_variant() {
        assert_eq!(Ok(ValueType::Nil), Value::Nil.as_value_type());
        assert_eq!(Ok(ValueType::Integer), Value::Integer(1).as_value_type());
        assert_eq!(Ok(ValueType::Real), Value::Real(1.0).as_value_type());
        assert_eq!(
            Ok(ValueType::List),
            Value::List(FlList::empty()).as_value_type()
        );
        assert_eq!(Ok(ValueType::Symbol), symbol("a").as_value_type());
        assert_eq!(
            Ok(ValueType::Text),
            Value::Text(Arc::from("t")).as_value_type()
        );
        assert_eq!(Ok(ValueType::Dict), Value::Dict(Arc::new(MapScope::new(Option::None))).as_value_type());
        let function = FlFunction::new(
            Position::anonymous_start(),
            "p",
            "f",
            "",
            Arc::new(vec![]),
            false,
            Box::new(|_scope: &Arc<dyn Scope>, _parameters: &Vec<Value>| Ok(Value::Nil)),
            Vec::new(),
        );
        assert_eq!(
            Ok(ValueType::Function),
            Value::Function(Arc::new(function)).as_value_type()
        );
    }

    #[test]
    fn evaluate_symbol_looks_up_value() {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));
        let _ = scope.define("a", ValueTypes::NUMBER, Value::Integer(42));

        assert_eq!(Ok(Value::Integer(42)), symbol("a").evaluate(&scope));
    }

    #[test]
    fn evaluate_unbound_symbol_is_nil() {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));

        assert_eq!(Ok(Value::Nil), symbol("unknown").evaluate(&scope));
    }

    #[test]
    fn evaluate_symbol_walks_scope_chain() {
        let global: Arc<dyn Scope> = Arc::new(MapScope::new(None));
        let _ = global.define("a", ValueTypes::NUMBER, Value::Integer(1));
        let _ = global.define("b", ValueTypes::NUMBER, Value::Integer(2));
        let local: Arc<dyn Scope> = Arc::new(MapScope::new(Some(Arc::clone(&global))));
        let _ = local.define("b", ValueTypes::NUMBER, Value::Integer(3));

        assert_eq!(Ok(Value::Integer(1)), symbol("a").evaluate(&local));
        assert_eq!(Ok(Value::Integer(3)), symbol("b").evaluate(&local));
    }

    #[test]
    fn evaluate_symbol_ignores_comment() {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));
        let _ = scope.define("a", ValueTypes::ALL, Value::Text(Arc::from("hello")));
        let commented = Value::Symbol(Symbol::new("a", Some("a comment"), None));

        assert_eq!(
            Ok(Value::Text(Arc::from("hello"))),
            commented.evaluate(&scope)
        );
    }

    fn global_with_functions() -> Arc<dyn Scope> {
        let scope: Arc<dyn Scope> = Arc::new(MapScope::new(None));
        // Eager, adds two integers.
        let add = FlFunction::new(
            Position::anonymous_start(),
            "package",
            "add",
            "adds two integers",
            Arc::new(vec![
                Parameter::new("a", "", ValueType::Integer, true),
                Parameter::new("b", "", ValueType::Integer, true),
            ]),
            false,
            Box::new(
                |_scope: &Arc<dyn Scope>, p: &Vec<Value>| match (&p[0], &p[1]) {
                    (Value::Integer(a), Value::Integer(b)) => Ok(Value::Integer(a + b)),
                    _ => Err(FlError::new("not integers")),
                },
            ),
            Vec::new(),
        );
        let _ = scope.define("add", ValueTypes::ALL, Value::Function(Arc::new(add)));
        scope
    }

    fn list(values: Vec<Value>) -> Value {
        Value::List(FlList::from_vec_values(values))
    }

    #[test]
    fn evaluate_list_calls_function_with_evaluated_parameters() {
        let scope = global_with_functions();
        let _ = scope.define("x", ValueTypes::NUMBER, Value::Integer(40));

        let call = list(vec![symbol("add"), symbol("x"), Value::Integer(2)]);

        assert_eq!(Ok(Value::Integer(42)), call.evaluate(&scope));
    }

    #[test]
    fn evaluate_list_evaluates_nested_lists() {
        let scope = global_with_functions();
        let inner = list(vec![symbol("add"), Value::Integer(1), Value::Integer(2)]);

        let call = list(vec![symbol("add"), inner, Value::Integer(4)]);

        assert_eq!(Ok(Value::Integer(7)), call.evaluate(&scope));
    }

    #[test]
    fn evaluate_empty_list_is_error() {
        let scope = global_with_functions();

        assert!(Value::List(FlList::empty()).evaluate(&scope).is_err());
    }

    #[test]
    fn evaluate_list_with_non_function_first_is_error() {
        let scope = global_with_functions();

        assert!(
            list(vec![Value::Integer(1), Value::Integer(2)])
                .evaluate(&scope)
                .is_err()
        );
        assert!(list(vec![symbol("unbound")]).evaluate(&scope).is_err());
    }

    #[test]
    fn evaluate_list_with_wrong_parameter_type_is_error() {
        let scope = global_with_functions();

        let call = list(vec![
            symbol("add"),
            Value::Text(Arc::from("a")),
            Value::Integer(2),
        ]);

        assert!(call.evaluate(&scope).is_err());
    }

    #[test]
    fn value_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Value>();
        assert_send_sync::<ValueTypes>();
    }

    #[test]
    fn boolean() {
        let t = Value::Boolean(true);
        assert_eq!("true", t.to_string());
        assert_eq!("false", Value::Boolean(false).to_string());
        assert_eq!(Ok(ValueType::Boolean), t.as_value_type());
        assert_eq!(Ok(true), t.as_boolean());
        assert!(Value::Integer(1).as_boolean().is_err());
        assert_eq!(t, t.clone());
        assert_ne!(t, Value::Boolean(false));
        assert_ne!(t, Value::Integer(1));
        assert!(t.evaluates_to_self());
        assert!(ValueTypes::BOOLEAN.contains(ValueType::Boolean));
        assert!(!ValueTypes::NUMBER.contains(ValueType::Boolean));
        assert!(ValueTypes::ALL.contains(ValueType::Boolean));
    }
}
