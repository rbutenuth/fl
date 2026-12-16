use crate::interpreter::function::{Parameter, Sample};
use crate::interpreter::{Engine, FlFunction, Scope};
use crate::interpreter::value::FlLazy;
use crate::interpreter::scope::MapScope;
use crate::list::FlList;
use std::collections::HashMap;
use crate::{FlError, Value, ValueTypes};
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

    FlFunction::put_in_scope(
        scope,
        "loops",
        "map-sequence",
        "Apply a lambda to all integers from start (inclusive) to end (exclusive). \
         End must not be less than start. The lambda must accept one parameter, the current \
         number. Result is a list of the lambda results for all numbers in the sequence.",
        vec![
            Parameter::new_from_spec("lambda", "Function with one parameter", "FE").unwrap(),
            Parameter::new_from_spec("start", "First number (inclusive)", "IE").unwrap(),
            Parameter::new_from_spec("end", "Last number (exclusive)", "IE").unwrap(),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let function = p[0].as_function()?;
            let start = p[1].as_integer()?;
            let end = p[2].as_integer()?;
            if start > end {
                return Err(FlError::new("start > end"));
            }
            let mut results = Vec::new();
            for current in start..end {
                results.push(function.call(scope, vec![Value::Integer(current)])?);
            }
            Ok(Value::List(FlList::from_vec_values(results)))
        }),
        vec![
            Sample::new("(map-sequence (lambda (i) (* i i)) 1 5)", "(1 4 9 16)"),
            Sample::new("(map-sequence (lambda (i) i) 3 3)", "()"),
            Sample::new("(map-sequence (lambda (i) i) 3 1)", "Error: start > end"),
            Sample::new("(map-sequence (lambda (i) (/ 1 0)) 1 2)", "Error: division by 0"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "loops",
        "reduce-sequence",
        "Reduce a sequence of integers from start (inclusive) to end (exclusive) to one value. \
         End may be smaller than start, in this case the sequence is decreasing. The lambda \
         must accept two parameters: accumulator and the current number. It must return the \
         new accumulator. Returns the accumulator after the last call.",
        vec![
            Parameter::new_from_spec("lambda", "Function with parameters accumulator and number", "FE")
                .unwrap(),
            Parameter::new_from_spec("accumulator", "Initial value of the accumulator", "E").unwrap(),
            Parameter::new_from_spec("start", "First number (inclusive)", "IE").unwrap(),
            Parameter::new_from_spec("end", "Last number (exclusive)", "IE").unwrap(),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let function = p[0].as_function()?;
            let mut accumulator = p[1].clone();
            let start = p[2].as_integer()?;
            let end = p[3].as_integer()?;
            let delta: i64 = if end >= start { 1 } else { -1 };
            let mut current = start;
            while current != end {
                accumulator = function.call(
                    scope,
                    vec![
                        FlLazy::new_evaluated(
                            accumulator,
                            ValueTypes::ALL,
                            "accumulator".to_string(),
                            Arc::clone(scope),
                        ),
                        Value::Integer(current),
                    ],
                )?;
                match current.checked_add(delta) {
                    Some(next) => current = next,
                    None => break,
                }
            }
            Ok(accumulator)
        }),
        vec![
            Sample::new("(reduce-sequence (lambda (acc i) (+ acc i)) 0 1 5)", "10"),
            Sample::new("(reduce-sequence (lambda (acc i) (+ acc i)) 0 4 0)", "10"),
            Sample::new("(reduce-sequence (lambda (acc i) (+ acc i)) 7 2 2)", "7"),
            Sample::new("(reduce-sequence (lambda (acc i) (add-front i acc)) '() 1 4)", "(3 2 1)"),
            Sample::new("(reduce-sequence (lambda (acc i) (/ 1 0)) 0 1 2)", "Error: division by 0"),
        ],
    );

}

pub fn add_list_loop_functions(scope: &dyn Scope) {
    let lambda_param = |description: &str| Parameter::new_from_spec("lambda", description, "FE").unwrap();
    let list_param = |description: &str| Parameter::new_from_spec("values", description, "LE").unwrap();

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
    
    FlFunction::put_in_scope(
        scope,
        "loops",
        "map",
        "Apply a lambda to all list elements and return a list with the results. \
         The lambda receives two parameters: List element, index (starting from 0).",
        vec![lambda_param("Function with parameters element and index"), list_param("The list to map")],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let function = p[0].as_function()?;
            let mut results = Vec::new();
            for (index, element) in p[1].as_list()?.into_iter().enumerate() {
                results.push(function.call(scope, vec![evaluated(scope, element, "element"), Value::Integer(index as i64)])?);
            }
            Ok(Value::List(FlList::from_vec_values(results)))
        }),
        vec![
            Sample::new("(map (lambda (e i) (* e 2)) '(1 2 3))", "(2 4 6)"),
            Sample::new("(map (lambda (e i) i) '(7 8 9))", "(0 1 2)"),
            Sample::new("(map (lambda (e i) e) '())", "()"),
            Sample::new("(map (lambda (e i) e) '((1 2) (3)))", "((1 2) (3))"),
            Sample::new("(map (lambda (e i) (/ e 0)) '(1))", "Error: division by 0"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "loops",
        "flat-map",
        "Apply a lambda to all list elements, the result of the lambda must be a list. \
         Return a list with the elements of all returned lists. \
         The lambda receives two parameters: List element, index (starting from 0).",
        vec![lambda_param("Function with parameters element and index"), list_param("The list to map")],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let function = p[0].as_function()?;
            let mut results = Vec::new();
            for (index, element) in p[1].as_list()?.into_iter().enumerate() {
                let result = function.call(scope, vec![evaluated(scope, element, "element"), Value::Integer(index as i64)])?;
                results.extend(result.as_list()?.into_iter());
            }
            Ok(Value::List(FlList::from_vec_values(results)))
        }),
        vec![
            Sample::new("(flat-map (lambda (e i) (list e e)) '(1 2))", "(1 1 2 2)"),
            Sample::new("(flat-map (lambda (e i) '()) '(1 2))", "()"),
            Sample::new("(flat-map (lambda (e i) e) '(1))", "Error: Not a list: Integer(1)"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "loops",
        "filter",
        "Return a list containing all elements for which the lambda returned true. \
         The lambda receives two parameters: List element, index (starting from 0).",
        vec![lambda_param("Function with parameters element and index"), list_param("The list to filter")],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let function = p[0].as_function()?;
            let mut results = Vec::new();
            for (index, element) in p[1].as_list()?.into_iter().enumerate() {
                let keep = function.call(
                    scope,
                    vec![evaluated(scope, element.clone(), "element"), Value::Integer(index as i64)],
                )?;
                if Engine::evaluate_to_boolean(&keep, scope)? {
                    results.push(element);
                }
            }
            Ok(Value::List(FlList::from_vec_values(results)))
        }),
        vec![
            Sample::new("(filter (lambda (e i) (gt e 1)) '(1 2 3))", "(2 3)"),
            Sample::new("(filter (lambda (e i) (eq i 0)) '(5 6 7))", "(5)"),
            Sample::new("(filter (lambda (e i) 1) '())", "()"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "loops",
        "reduce",
        "Reduce a list to one value. The lambda must accept three parameters: accumulator, \
         value and index (starting at 0). It must return the new accumulator.",
        vec![
            lambda_param("Function with parameters accumulator, value and index"),
            Parameter::new_from_spec("accumulator", "Initial value of the accumulator", "E").unwrap(),
            list_param("The list to reduce"),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let function = p[0].as_function()?;
            let mut accumulator = p[1].clone();
            for (index, element) in p[2].as_list()?.into_iter().enumerate() {
                accumulator = function.call(
                    scope,
                    vec![
                        evaluated(scope, accumulator, "accumulator"),
                        evaluated(scope, element, "value"),
                        Value::Integer(index as i64),
                    ],
                )?;
            }
            Ok(accumulator)
        }),
        vec![
            Sample::new("(reduce (lambda (acc value index) (+ acc value)) 0 '(1 2 3 4 5 6))", "21"),
            Sample::new("(reduce (lambda (acc value index) (+ acc index)) 0 '(7 7 7))", "3"),
            Sample::new("(reduce (lambda (acc value index) (add-front value acc)) '() '(1 2 3))", "(3 2 1)"),
            Sample::new("(reduce (lambda (acc value index) 1) 42 '())", "42"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "loops",
        "combine",
        "Take two lists as input, call a lambda with three parameters (element from first list, \
         element from second list, index) and return a list with the results. \
         Stops when the shorter list ends.",
        vec![
            lambda_param("Function with parameters first, second and index"),
            Parameter::new_from_spec("list-1", "The first list", "LE").unwrap(),
            Parameter::new_from_spec("list-2", "The second list", "LE").unwrap(),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let function = p[0].as_function()?;
            let mut results = Vec::new();
            for (index, (first, second)) in p[1].as_list()?.into_iter().zip(p[2].as_list()?.into_iter()).enumerate() {
                results.push(function.call(
                    scope,
                    vec![
                        evaluated(scope, first, "first"),
                        evaluated(scope, second, "second"),
                        Value::Integer(index as i64),
                    ],
                )?);
            }
            Ok(Value::List(FlList::from_vec_values(results)))
        }),
        vec![
            Sample::new("(combine (lambda (a b i) (+ a b)) '(1 2 3) '(10 20 30))", "(11 22 33)"),
            Sample::new("(combine (lambda (a b i) (+ a b)) '(1 2 3) '(10))", "(11)"),
            Sample::new("(combine (lambda (a b i) i) '() '(1))", "()"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "loops",
        "split-by",
        "Split a list into a list of several lists. Each time the lambda returns true, a new \
         list is started. The lambda is called with two arguments: A list element and a counter \
         (starting at 0). The result of the lambda for the first list element is ignored.",
        vec![lambda_param("Function with parameters element and index"), list_param("The list to split")],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let function = p[0].as_function()?;
            let mut lists: Vec<Vec<Value>> = Vec::new();
            for (index, element) in p[1].as_list()?.into_iter().enumerate() {
                let split = function.call(
                    scope,
                    vec![evaluated(scope, element.clone(), "element"), Value::Integer(index as i64)],
                )?;
                if index == 0 || Engine::evaluate_to_boolean(&split, scope)? {
                    lists.push(Vec::new());
                }
                lists.last_mut().expect("a list was started").push(element);
            }
            Ok(Value::List(FlList::from_vec_values(
                lists.into_iter().map(|l| Value::List(FlList::from_vec_values(l))).collect(),
            )))
        }),
        vec![
            Sample::new("(split-by (lambda (e i) (eq e 0)) '(1 2 0 3 0 4 5))", "((1 2) (0 3) (0 4 5))"),
            Sample::new("(split-by (lambda (e i) 1) '(1 2 3))", "((1) (2) (3))"),
            Sample::new("(split-by (lambda (e i) 0) '(1 2 3))", "((1 2 3))"),
            Sample::new("(split-by (lambda (e i) 1) '())", "()"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "loops",
        "group-by",
        "Convert a list into a dictionary of lists. The key is the result of the lambda, \
         converted to text. The lambda is called with two arguments: A list element and a counter \
         (starting at 0). When the result of the lambda is nil, the element is ignored.",
        vec![lambda_param("Function with parameters element and index"), list_param("The list to group")],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let function = p[0].as_function()?;
            let mut keys: Vec<String> = Vec::new();
            let mut groups: HashMap<String, Vec<Value>> = HashMap::new();
            for (index, element) in p[1].as_list()?.into_iter().enumerate() {
                let key = function.call(
                    scope,
                    vec![evaluated(scope, element.clone(), "element"), Value::Integer(index as i64)],
                )?;
                if let Value::Nil = key {
                    continue;
                }
                let key = match key {
                    Value::Text(text) => text.to_string(),
                    other => other.to_string(),
                };
                if !groups.contains_key(&key) {
                    keys.push(key.clone());
                }
                groups.entry(key).or_default().push(element);
            }
            let dict = MapScope::new(None);
            for key in keys {
                let values = groups.remove(&key).expect("key was collected");
                dict.define(&key, ValueTypes::ALL, Value::List(FlList::from_vec_values(values)))?;
            }
            Ok(Value::Dict(Arc::new(dict)))
        }),
        vec![
            Sample::new(
                "(dict-get (group-by (lambda (e i) (if-else (gt e 2) \"big\" \"small\")) '(1 2 3 4)) \"big\")",
                "(3 4)",
            ),
            Sample::new("(dict-get (group-by (lambda (e i) e) '(1 1 2)) \"1\")", "(1 1)"),
            Sample::new("(dict-get (group-by (lambda (e i) nil) '(1 1 2)) \"1\")", "nil"),
        ],
    );

    FlFunction::put_in_scope(
        scope,
        "loops",
        "map-to-dict",
        "Apply lambdas to all list elements and return a dictionary. The key-lambda receives a \
         list element and the index (starting from 0) and must return the key as text. When the \
         key is nil, nothing is put into the dictionary. The value-lambda receives three \
         parameters: the previous value for the key (nil if there is none), the list element and \
         the index. Mappings are added like a put: they overwrite each other, and a nil value \
         removes the mapping.",
        vec![
            Parameter::new_from_spec("key-lambda", "Function with parameters element and index", "FE").unwrap(),
            Parameter::new_from_spec("value-lambda", "Function with parameters previous, element and index", "FE")
                .unwrap(),
            list_param("The list to map"),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let key_function = p[0].as_function()?;
            let value_function = p[1].as_function()?;
            let dict = MapScope::new(None);
            for (index, element) in p[2].as_list()?.into_iter().enumerate() {
                let index = Value::Integer(index as i64);
                let key = key_function.call(
                    scope,
                    vec![evaluated(scope, element.clone(), "element"), index.clone()],
                )?;
                if let Value::Nil = key {
                    continue;
                }
                let key = key.as_text()?;
                let value = value_function.call(
                    scope,
                    vec![
                        evaluated(scope, dict.get(&key), "previous"),
                        evaluated(scope, element, "element"),
                        index,
                    ],
                )?;
                if let Value::Nil = value {
                    let _ = dict.undefine(&key);
                } else if dict.set_local(&key, value.clone()).is_err() {
                    dict.define(&key, ValueTypes::ALL, value)?;
                }
            }
            Ok(Value::Dict(Arc::new(dict)))
        }),
        vec![
            Sample::new(
                "(dict-get (map-to-dict (lambda (e i) e) (lambda (prev e i) (add-front i (list e))) '(\"a\" \"b\")) \"b\")",
                "(1 \"b\")",
            ),
            Sample::new(
                "(dict-get (map-to-dict (lambda (e i) \"k\") (lambda (prev e i) (if-else prev (+ prev e) e)) '(1 2 3)) \"k\")",
                "6",
            ),
            Sample::new(
                "(dict-get (map-to-dict (lambda (e i) nil) (lambda (prev e i) e) '(1)) \"k\")",
                "nil",
            ),
            Sample::new(
                "(dict-get (map-to-dict (lambda (e i) \"k\") (lambda (prev e i) (if-else (eq i 1) nil e)) '(1 2)) \"k\")",
                "nil",
            ),
        ],
    );
}

fn evaluated(scope: &Arc<dyn Scope>, value: Value, name: &str) -> Value {
    FlLazy::new_evaluated(value, ValueTypes::ALL, name.to_string(), Arc::clone(scope))
}
