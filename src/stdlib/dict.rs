use std::sync::Arc;
use crate::interpreter::function::{Parameter, Sample};
use crate::interpreter::scope::MapScope;
use crate::list::FlList;
use crate::{FlError, Value, ValueTypes, interpreter::{FlFunction, Scope}};


pub fn add_dict_functions(scope: &dyn Scope) {
    FlFunction::put_in_scope(
        &*scope,
        "dict",
        "dict",
        "Create a new dictionary.",
        vec![Parameter::new_from_spec("triples", "Text, type, value triples to add", "E").unwrap()],
        true,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            if p.len() % 3 != 0 {
                return Err(FlError::new(format!(
                    "dict expects triples of key, type spec and value, but got {} parameters",
                    p.len()
                )));
            }
            let dict = MapScope::new(None);
            for triple in p.chunks(3) {
                let key = triple[0].as_text()?;
                let spec = triple[1].as_text()?;
                let types = MapScope::type_from_spec(&*spec)?;
                dict.define(&key, types, triple[2].clone())?;
            }
            Ok(Value::Dict(Arc::new(dict)))
        }),
        vec![
            Sample::new("(dict-get (dict \"a\" \"\" 1) \"a\")", "1"),
            Sample::new("(dict-get (dict \"a\" \"\" 1) \"b\")", "nil"),
            ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "dict",
        "nested-dict",
        "Create a new dictionary with a parent dictionary. Lookups of keys not found in \
            the new dictionary continue in the parent.",
        vec![
            Parameter::new_from_spec("parent", "the parent dictionary", "DE").unwrap(),
            Parameter::new_from_spec("triples", "Text, type, value triples to add", "E").unwrap(),
        ],
        true,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            if (p.len() - 1) % 3 != 0 {
                return Err(FlError::new(format!(
                    "nested-dict expects a parent and triples of key, type spec and value, but got {} parameters",
                    p.len()
                )));
            }
            let parent: Arc<dyn Scope> = p[0].as_dict()?;
            let dict = MapScope::new(Some(parent));
            for triple in p[1..].chunks(3) {
                let key = triple[0].as_text()?;
                let spec = triple[1].as_text()?;
                let types = MapScope::type_from_spec(&*spec)?;
                dict.define(&key, types, triple[2].clone())?;
            }
            Ok(Value::Dict(Arc::new(dict)))
        }),
        vec![
            Sample::new(
                "(dict-get (nested-dict (dict \"a\" \"\" 1) \"b\" \"\" 2) \"a\")",
                "1",
            ),
            Sample::new(
                "(dict-get (nested-dict (dict \"a\" \"\" 1) \"b\" \"\" 2) \"b\")",
                "2",
            ),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "dict",
        "dict-get",
        "Get the value for a key from a dictionary, nil if the key is not in the dictionary.",
        vec![
            Parameter::new_from_spec("dict", "the dictionary to read from", "DE").unwrap(),
            Parameter::new_from_spec("key", "key to look up", "TE").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let key = p[1].as_text()?;
            Ok(p[0].as_dict()?.get(&key))
        }),
        vec![
            Sample::new("(dict-get (dict \"a\" \"\" 1) \"a\")", "1"),
            Sample::new("(dict-get (dict \"a\" \"\" 1) \"b\")", "nil"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "dict",
        "dict-def",
        "Define a key in a dictionary, with a type spec restricting the allowed values. \
            The key must not be defined in the dictionary yet.",
        vec![
            Parameter::new_from_spec("dict", "the dictionary to change", "DE").unwrap(),
            Parameter::new_from_spec("key", "key to define", "TE").unwrap(),
            Parameter::new_from_spec(
                "typespec",
                "letters of the allowed types, empty for all types",
                "TE",
            )
            .unwrap(),
            Parameter::new_from_spec("value", "value to assign", "E").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let key = p[1].as_text()?;
            let types = MapScope::type_from_spec(&*p[2].as_text()?)?;
            p[0].as_dict()?.define(&key, types, p[3].clone())?;
            Ok(Value::Nil)
        }),
        vec![
            Sample::new(
                "(list (def d (dict)) (dict-def d \"a\" \"\" 1) (dict-get d \"a\"))",
                "(nil nil 1)",
            ),
            Sample::new(
                "(list (def d (dict \"a\" \"\" 1)) (dict-def d \"a\" \"\" 2))",
                "Error: \"a\" is already defined in scope",
            ),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "dict",
        "dict-set",
        "Replace the value of an existing key in a dictionary, the new value must match \
            the type spec given in dict-def. Returns the old value.",
        vec![
            Parameter::new_from_spec("dict", "the dictionary to change", "DE").unwrap(),
            Parameter::new_from_spec("key", "key to change", "TE").unwrap(),
            Parameter::new_from_spec("value", "new value", "E").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let key = p[1].as_text()?;
            p[0].as_dict()?.set(&key, p[2].clone())
        }),
        vec![Sample::new(
            "(list (def d (dict \"a\" \"\" 1)) (dict-set d \"a\" 2) (dict-get d \"a\"))",
            "(nil 1 2)",
        )],
    );

    FlFunction::put_in_scope(
        &*scope,
        "dict",
        "dict-keys",
        "Return a list with all keys of a dictionary, in no particular order.",
        vec![Parameter::new_from_spec("dict", "the dictionary to read from", "DE").unwrap()],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let keys: Vec<String> = p[0]
                .as_dict()?
                .entries()
                .into_iter()
                .map(|entry| entry.key)
                .collect();
            let keys = keys.into_iter().map(|k| Value::Text(Arc::from(k))).collect();
            Ok(Value::List(FlList::from_vec_values(keys)))
        }),
        vec![
            Sample::new("(dict-keys (dict \"a\" \"\" 1))", "(\"a\")"),
            Sample::new("(dict-keys (dict))", "()"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "dict",
        "dict-values",
        "Return a list with all values of a dictionary, in no particular order.",
        vec![Parameter::new_from_spec("dict", "the dictionary to read from", "DE").unwrap()],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let values = p[0]
                .as_dict()?
                .entries()
                .into_iter()
                .map(|entry| entry.value)
                .collect();
            Ok(Value::List(FlList::from_vec_values(values)))
        }),
        vec![
            Sample::new("(dict-values (dict \"a\" \"\" 1))", "(1)"),
            Sample::new("(dict-values (dict))", "()"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "dict",
        "dict-entries",
        "Return a list with all entries of a dictionary, in no particular order. \
            Each entry is a list with two elements: key and value.",
        vec![Parameter::new_from_spec("dict", "the dictionary to read from", "DE").unwrap()],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let entries = p[0]
                .as_dict()?
                .entries()
                .into_iter()
                .map(|entry| {
                    Value::List(FlList::from_vec_values(vec![
                        Value::Text(Arc::from(entry.key)),
                        entry.value,
                    ]))
                })
                .collect();
            Ok(Value::List(FlList::from_vec_values(entries)))
        }),
        vec![
            Sample::new("(dict-entries (dict \"a\" \"\" 1))", "((\"a\" 1))"),
            Sample::new("(dict-entries (dict))", "()"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "dict",
        "dict-size",
        "Return the number of entries in a dictionary.",
        vec![Parameter::new_from_spec("dict", "the dictionary to count", "DE").unwrap()],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            Ok(Value::Integer(p[0].as_dict()?.number_of_entries() as i64))
        }),
        vec![
            Sample::new("(dict-size (dict \"a\" \"\" 1 \"b\" \"\" 2))", "2"),
            Sample::new("(dict-size (dict))", "0"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "dict",
        "object",
        "Create a new object. This is a dictionary with the current scope as parent. \
            The expressions are evaluated in the new dictionary, the result is the dictionary.",
        vec![Parameter::new_from_spec("code", "Expressions to evaluate in the new object", "").unwrap()],
        true,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let dict = Arc::new(MapScope::new(Some(Arc::clone(scope))));
            let object_scope: Arc<dyn Scope> = dict.clone();
            for expression in p {
                expression.evaluate(&object_scope)?;
            }
            Ok(Value::Dict(dict))
        }),
        vec![
            Sample::new("(dict-get (object (def a 1)) \"a\")", "1"),
            Sample::new("(dict-size (object))", "0"),
        ],
    );

    FlFunction::put_in_scope(
        &*scope,
        "dict",
        "def-object",
        "Shortcut for (def name:D (object code...)): Create a new object and define it \
            under the given name in the current scope. Returns nil",
        vec![
            Parameter::new_from_spec("name", "name of the object", "S").unwrap(),
            Parameter::new_from_spec("code", "Expressions to evaluate in the new object", "").unwrap(),
        ],
        true,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>| {
            let name = p[0].as_identifier()?;
            let dict = Arc::new(MapScope::new(Some(Arc::clone(scope))));
            let object_scope: Arc<dyn Scope> = dict.clone();
            for expression in &p[1..] {
                expression.evaluate(&object_scope)?;
            }
            scope.define(&name, ValueTypes::DICT, Value::Dict(dict))?;
            Ok(Value::Nil)
        }),
        vec![
            Sample::new(
                "(list (def-object o (def a 1)) (dict-get o \"a\"))",
                "(nil 1)",
            ),
            // A function is bound to the object it is called on, not to where it was defined.
            Sample::new(
                "(list (def-function get-x () x) (def-object d (def x 7)) (d get-x))",
                "(<function get-x> nil 7)",
            ),
        ],
    );
}
