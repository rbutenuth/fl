use crate::interpreter::function::{Callable, Parameter, Sample};
use crate::interpreter::parameter_scope::ParameterScope;
use crate::interpreter::{FlFunction, Scope, Symbol};
use crate::list::FlList;
use crate::{FlError, Position, Value, ValueType, ValueTypes};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug)]
pub struct ParameterPlaceholder {
    pub symbol: Symbol,
    pub index: usize,
}

impl ParameterPlaceholder {
    pub fn new(symbol: Symbol, index: usize) -> Self {
        ParameterPlaceholder { symbol, index }
    }

    pub fn evaluate(&self, scope: &Arc<dyn Scope>) -> Result<Value, FlError> {
        match scope.parameter_scope() {
            Some(p) => match p.get(self.index) {
                Value::Lazy(lazy) => lazy.evaluate(),
                other => Ok(other),
            },
            None => Err(FlError::new(
                "did not find parameter scope (should never happen)",
            )),
        }
    }

    pub fn quote(&self, scope: &Arc<dyn Scope>) -> Result<Value, FlError> {
        match scope.parameter_scope() {
            Some(p) => match p.get(self.index) {
                Value::Lazy(lazy) => Ok(lazy.original_expression()),
                other => Ok(other),
            },
            None => Err(FlError::new(
                "did not find parameter scope (should never happen)",
            )),
        }
    }
}

/// Body + defining scope of a function created at runtime.
struct LambdaCallable {
    code: Vec<Value>,
    parameters: Arc<Vec<Parameter>>,
    name_to_index: Arc<HashMap<String, usize>>,
    defining_scope: Arc<dyn Scope>,
    is_vararg: bool,
}

impl Callable for LambdaCallable {
    fn call(&self, caller_scope: &Arc<dyn Scope>, args: &Vec<Value>) -> Result<Value, FlError> {
        self.run(caller_scope, &self.defining_scope, args)
    }

    fn call_bound(&self, object: &Arc<dyn Scope>, args: &Vec<Value>) -> Result<Value, FlError> {
        self.run(object, object, args)
    }
}

impl LambdaCallable {
    /// Run the body in a new parameter scope on top of `parent`.
    fn run(
        &self,
        caller_scope: &Arc<dyn Scope>,
        parent: &Arc<dyn Scope>,
        args: &Vec<Value>,
    ) -> Result<Value, FlError> {
        // Eager arguments are already evaluated by the caller, all others become lazy.
        let prepare = |arg: &Value, types: ValueTypes, name: String, eager: bool| {
            if eager {
                arg.clone()
            } else {
                FlFunction::make_lazy(arg.clone(), types, name, caller_scope)
            }
        };
        let parameters = if self.is_vararg {
            let fixed = self.parameters.len().saturating_sub(1);
            let last = self.parameters.last().expect("vararg has a parameter");
            let mut parameters: Vec<Value> = args
                .iter()
                .take(fixed)
                .zip(self.parameters.iter())
                .map(|(arg, p)| prepare(arg, p.types(), p.name(), p.is_eager()))
                .collect();
            let rest: Vec<Value> = args
                .iter()
                .skip(fixed)
                .map(|arg| prepare(arg, last.types(), last.name(), last.is_eager()))
                .collect();
            parameters.push(Value::List(FlList::from_vec_values(rest)));
            parameters
        } else {
            args.iter()
                .zip(self.parameters.iter())
                .map(|(arg, p)| prepare(arg, p.types(), p.name(), p.is_eager()))
                .collect()
        };
        let parameter_scope = ParameterScope::new(
            parent.clone(),
            self.name_to_index.clone(),
            self.parameters.iter().map(|p| p.types()).collect(),
            Arc::new(parameters),
        );

        let arc_scope: Arc<dyn Scope> = Arc::new(parameter_scope);
        let mut result = Value::Nil;
        for expression in &self.code {
            result = expression.evaluate(&arc_scope)?;
        }
        Ok(result)
    }
}

fn compile_all(code: &[Value], name_to_index: &HashMap<String, usize>) -> Vec<Value> {
    code.iter().map(|v| compile(v, name_to_index)).collect()
}

/// Replace every symbol that names a parameter by a `Value::Parameter` with the
/// parameter's index. Lists are compiled recursively. A `Parameter` of an outer
/// function is re-bound: if the name is a parameter here, it gets the new index,
/// otherwise it is turned back into its symbol.
fn compile(code: &Value, name_to_index: &HashMap<String, usize>) -> Value {
    match code {
        Value::List(list) => {
            let elements: Vec<Value> = list
                .into_iter()
                .map(|v| compile(&v, name_to_index))
                .collect();
            Value::List(FlList::from_vec_values(elements))
        }
        Value::Symbol(s) => match name_to_index.get(s.name()) {
            Some(&index) => Value::Parameter(Arc::new(ParameterPlaceholder::new(s.clone(), index))),
            None => code.clone(),
        },
        Value::Parameter(p) => match name_to_index.get(p.symbol.name()) {
            Some(&index) => {
                Value::Parameter(Arc::new(ParameterPlaceholder::new(p.symbol.clone(), index)))
            }
            None => Value::Symbol(p.symbol.clone()),
        },
        _ => code.clone(),
    }
}

/// Build a function value from a parameter list and the body expressions.
/// The function captures `scope` as its defining scope.
fn create_function(
    scope: &Arc<dyn Scope>,
    function_name: &str,
    parameter_list: &Value,
    body: &[Value],
) -> Result<Value, FlError> {
    let list = parameter_list.as_list()?;
    let mut names: Vec<String> = Vec::new();
    let mut name_to_index: HashMap<String, usize> = HashMap::new();
    let mut parameters = Vec::new();
    let mut is_vararg = false;
    let mut position = Position::anonymous_start();
    for (i, v) in list.into_iter().enumerate() {
        // When lambda is called within a function and a parameter name of the outer
        // function clashes with a parameter name of the lambda, the outer function's
        // compilation has turned the symbol into a Parameter: use its symbol.
        let symbol = match &v {
            Value::Parameter(p) => p.symbol.clone(),
            _ => v.as_symbol()?,
        };
        if i == 0 {
            if let Some(pos) = symbol.position() {
                position = pos.clone();
            }
        }
        // "name:spec" splits into name and type spec; without a spec the parameter is lazy.
        let (name, spec) = symbol.name().split_once(':').unwrap_or((symbol.name(), ""));
        // "..." at the end of the last parameter's name marks the function as vararg.
        let name = match name.strip_suffix("...") {
            Some(stripped) if i + 1 == list.len() => {
                is_vararg = true;
                stripped
            }
            _ => name,
        }
        .to_string();
        if name_to_index.contains_key(&name) {
            return Err(FlError::new(format!("Duplicate parameter {}", name)));
        }
        name_to_index.insert(name.clone(), i);
        parameters.push(Parameter::new_from_spec(
            name.clone(),
            symbol.comment().unwrap_or(""),
            spec,
        )?);
        names.push(name);
    }
    let parameters = Arc::new(parameters);
    let callable = LambdaCallable {
        code: compile_all(body, &name_to_index),
        parameters: parameters.clone(),
        name_to_index: Arc::new(name_to_index),
        defining_scope: Arc::clone(scope),
        is_vararg,
    };
    Ok(Value::Function(Arc::new(FlFunction::new(
        position,
        "functions",
        function_name,
        "",
        parameters,
        is_vararg,
        Box::new(callable),
        vec![],
    ))))
}

/// The parameter list of a dynamic function may contain texts: "x:i" is the same as the
/// symbol x:i. Everything else is left as is, `create_function` checks for symbols.
fn texts_to_symbols(parameter_list: &Value) -> Result<Value, FlError> {
    let elements: Vec<Value> = parameter_list
        .as_list()?
        .into_iter()
        .map(|v| match v {
            Value::Text(text) => Value::Symbol(Symbol::new(&text, None, None)),
            other => other,
        })
        .collect();
    Ok(Value::List(FlList::from_vec_values(elements)))
}

pub fn add_lambda_functions(scope: &dyn Scope) {
    FlFunction::put_in_scope(
        scope,
        "functions",
        "lambda",
        "Create an anonymous function.",
        vec![
            Parameter::new_from_spec("parameter-list", "A list of symbols", "L").unwrap(),
            Parameter::new_from_spec("code", "The body of the function, expressions.", "").unwrap(),
        ],
        true, // body = any number of expressions
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            create_function(scope, "lambda", &p[0], &p[1..])
        }),
        vec![
            Sample::new("((lambda (x) (* x x)) 7)", "49"),
            Sample::new("((lambda (x y) (+ x y)) 1 2)", "3"),
            Sample::new("((lambda () 42))", "42"),
            Sample::new("(pipeline y 10 ((lambda (x) (+ x y)) 1))", "11"), // captures defining scope
            Sample::new("((lambda (x y...) (list x y)) 1)", "(1 ())"),
            Sample::new("((lambda (x y...) (list x y)) 1 2)", "(1 (2))"),
            Sample::new("((lambda (x y...) (list x y)) 1 2 3)", "(1 (2 3))"),
            Sample::new("(((lambda (x y) (+ x y)) 1) 2)", "3"), // Currying
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "functions",
        "def-function",
        "Create a named function, define it in current scope and return it.",
        vec![
            Parameter::new_from_spec("name", "", "LST").unwrap(),
            Parameter::new_from_spec("parameter-list", "A list of symbols", "L").unwrap(),
            Parameter::new_from_spec("code", "The body of the function, expressions.", "").unwrap(),
        ],
        true, // body = any number of expressions
        Box::new(move |scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let name = match &p[0] {
                Value::Parameter(key) => key.symbol.name().to_string(),
                other => other.as_identifier()?,
            };
            let function = create_function(scope, &name, &p[1], &p[2..])?;
            // Defined in the current scope, so the function can call itself by name.
            scope.define(&name, ValueType::Function.into(), function.clone())?;
            Ok(function)
        }),
        vec![
            Sample::new("(list (def-function square (x) (* x x)) (square 7))", "(<function square> 49)"),
            Sample::new("(list (def-function add (x:i y:i) (+ x y)) (add 1 2))", "(<function add> 3)"),
            Sample::new(
                "(list (def-function fac (n) (if-else (le n 1) 1 (* n (fac (- n 1))))) (fac 5))",
                "(<function fac> 120)",
            ),
            Sample::new(
                "(list (def-function a (x) x) (def-function a (x) x))",
                "Error: \"a\" is already defined in scope",
            ),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "functions",
        "lambda-dynamic",
        "Create an anonymous function. In contrast to lambda, both parameters are evaluated: \
         The first one must result in a list of symbols and / or texts (the parameter names), \
         the second one in a list of expressions (the body of the function).",
        vec![
            Parameter::new_from_spec("parameter-list", "A list of symbols and / or texts", "EL")
                .unwrap(),
            Parameter::new_from_spec("code-list", "A list of expressions", "EL").unwrap(),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let code: Vec<Value> = p[1].as_list()?.into_iter().collect();
            create_function(scope, "lambda", &texts_to_symbols(&p[0])?, &code)
        }),
        vec![
            Sample::new("((lambda-dynamic '(x) '((* x x))) 7)", "49"),
            Sample::new("((lambda-dynamic '(x y) '((+ x y))) 1 2)", "3"),
            Sample::new("((lambda-dynamic '(\"x\" \"y:i\") '((- x y))) 5 2)", "3"),
            Sample::new("((lambda-dynamic '() '(42)))", "42"),
            Sample::new("((lambda-dynamic '(x) '()) 1)", "nil"),
            Sample::new("((lambda-dynamic '(x y...) '((list x y))) 1 2 3)", "(1 (2 3))"),
            Sample::new(
                "((lambda-dynamic (list 'x) (list (list '* 'x 3))) 4)",
                "12",
            ),
            Sample::new("(((lambda-dynamic '(x y) '((+ x y))) 1) 2)", "3"), // Currying
            Sample::new(
                "(lambda-dynamic 1 '())",
                "Error: Variable parameter-list expects List, but got Integer",
            ),
            Sample::new(
                "(lambda-dynamic '() 1)",
                "Error: Variable code-list expects List, but got Integer",
            ),
            Sample::new("(lambda-dynamic '(1) '())", "Error: Not a symbol: Integer(1)"),
            Sample::new(
                "(lambda-dynamic '(x x) '())",
                "Error: Duplicate parameter x",
            ),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "functions",
        "def-function-dynamic",
        "Create a named function, define it in current scope and return it. In contrast to \
         def-function, all parameters are evaluated: The name must result in a symbol or a text, \
         the parameter list in a list of symbols and / or texts and the code in a list of \
         expressions.",
        vec![
            Parameter::new_from_spec("name", "A symbol or a text", "EST").unwrap(),
            Parameter::new_from_spec("parameter-list", "A list of symbols and / or texts", "EL")
                .unwrap(),
            Parameter::new_from_spec("code-list", "A list of expressions", "EL").unwrap(),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let name = p[0].as_identifier()?;
            let code: Vec<Value> = p[2].as_list()?.into_iter().collect();
            let function = create_function(scope, &name, &texts_to_symbols(&p[1])?, &code)?;
            scope.define(&name, ValueType::Function.into(), function.clone())?;
            Ok(function)
        }),
        vec![
            Sample::new(
                "(list (def-function-dynamic 'square '(x) '((* x x))) (square 7))",
                "(<function square> 49)",
            ),
            Sample::new(
                "(list (def-function-dynamic \"cube\" '(x) '((* x x x))) (cube 2))",
                "(<function cube> 8)",
            ),
            Sample::new(
                "(list (def-function-dynamic (symbol \"answer\") '() '(42)) (answer))",
                "(<function answer> 42)",
            ),
            Sample::new(
                "(list (def-function-dynamic 'add '(x:i y:i) '((+ x y))) (add 1 2))",
                "(<function add> 3)",
            ),
            Sample::new(
                "(list (def-function-dynamic 'fac '(n) '((if-else (le n 1) 1 (* n (fac (- n 1)))))) (fac 5))",
                "(<function fac> 120)",
            ),
            Sample::new(
                "(list (def-function-dynamic 'a '(x) '(x)) (def-function-dynamic 'a '(x) '(x)))",
                "Error: \"a\" is already defined in scope",
            ),
            Sample::new(
                "(def-function-dynamic 1 '() '())",
                "Error: Variable name expects Symbol or Text, but got Integer",
            ),
        ],
    );
}
