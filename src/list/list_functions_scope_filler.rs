use std::sync::Arc;
use crate::{FlError, Value, interpreter::{FlFunction, Scope}, list::FlList};
use crate::interpreter::function::{Sample, Parameter, evaluate_to_integer};
use crate::interpreter::Engine;

pub fn add_list_functions(scope: &dyn Scope) {

        FlFunction::put_in_scope(&*scope, 
        "list",
        "add-front",
        "Return a new list with expression added in front of the given list.",
        vec![
            Parameter::new_from_spec("value", "Value to add", "E").unwrap(),
            Parameter::new_from_spec("list", "List where element is added.", "EL").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            Ok(Value::List(FlList::add_at_start(&p[1].as_list()?, p[0].clone())))
        }),
        vec![Sample::new("(add-front 1 '(2))", "(1 2)")]);

        FlFunction::put_in_scope(&*scope, 
        "list",
        "add-end",
        "Return a new list with expression added in front of the given list.",
        vec![
            Parameter::new_from_spec("list", "List where element is added.", "EL").unwrap(),
            Parameter::new_from_spec("value", "Value to add.", "E").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            Ok(Value::List(FlList::add_at_end(&p[0].as_list()?, p[1].clone())))
        }),
        vec![Sample::new("(add-end '(1) 2)", "(1 2)")]);

        FlFunction::put_in_scope(&*scope, 
        "list",
        "append",
        "Return the concatenation of two lists.",
        vec![
            Parameter::new_from_spec("first", "First list.", "EL").unwrap(),
            Parameter::new_from_spec("second", "Second list", "EL").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            Ok(Value::List(FlList::append(&p[0].as_list()?, &p[1].as_list()?)))
        }),
        vec![Sample::new("(append '(1 2) '(3 4))", "(1 2 3 4)")]);

        FlFunction::put_in_scope(&*scope, 
        "list",
        "first",
        "First element, error on empty list.",
        vec![
            Parameter::new_from_spec("list", "Non empty list.", "EL").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            FlList::first(&p[0].as_list()?)
        }),
        vec![
            Sample::new("(first '(1 2 3))", "1"),
            Sample::new("(first '())", "Error: first on empty list"),]);

        FlFunction::put_in_scope(&*scope, 
        "list",
        "last",
        "Last element, error on empty list.",
        vec![
            Parameter::new_from_spec("list", "Non empty list.", "EL").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            FlList::last(&p[0].as_list()?)
        }),
        vec![
            Sample::new("(last '(1 2 3))", "3"),
            Sample::new("(last '())", "Error: last on empty list"),]);
        
        FlFunction::put_in_scope(&*scope, 
        "list",
        "get-element",
        "Get one element from a non empty list.",
        vec![
            Parameter::new_from_spec("list", "Non empty list.", "EL").unwrap(),
            Parameter::new_from_spec("index", "Index (starting at 0) of element to get.", "EI").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            FlList::get(&p[0].as_list()?, p[1].as_integer()? as isize)
        }),
        vec![Sample::new("(get-element '(1 2 3) 1)", "2")]);
        
        FlFunction::put_in_scope(&*scope, 
        "list",
        "set-element",
        "Set (replace) one element of a list.",
        vec![
            Parameter::new_from_spec("list", "Non empty list.", "EL").unwrap(),
            Parameter::new_from_spec("index", "Index (starting at 0) of element to set.", "EI").unwrap(),
            Parameter::new_from_spec("element", "New value.", "E").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            Ok(Value::List(FlList::set(&p[0].as_list()?, p[1].as_integer()? as isize, p[2].clone())?))
        }),
        vec![Sample::new("(set-element '(1 2 3) 1 42)", "(1 42 3)")]);
        
        FlFunction::put_in_scope(&*scope, 
        "list",
        "replace-elements",
        "Replace some elements from this list with elements of another list. \
              It is not required for the second list to have the same number of elements \
              as elements are removed from the original list. from is the index of the \
              first replaced element, new-elements is the list with the new elements, \
              num-replaced elements will be removed.",
        vec![
            Parameter::new_from_spec("list", "list.", "EL").unwrap(),
            Parameter::new_from_spec("from", "Index of first replaced element (starting at 0)", "EI").unwrap(),
            Parameter::new_from_spec("new-elements", "A list with new elements.", "EL").unwrap(),
            Parameter::new_from_spec("num-replaced", "Number of elements to remove which will be removed.", "EI").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            Ok(Value::List(FlList::replace_elements(
                &p[0].as_list()?, 
                p[1].as_integer()? as isize, 
                &p[2].as_list().clone()?,
                p[3].as_integer()? as isize
            )?))
        }),
        vec![Sample::new("(replace-elements '(1 2 3 4) 1 '(7 8 9) 2)", "(1 7 8 9 4)")]);

        FlFunction::put_in_scope(&*scope, 
        "list",
        "list",
        "Create a list from the parameters.",
        vec![
            Parameter::new_from_spec("values", "The values to create a list from.", "E").unwrap(),
        ],
        true,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            Ok(Value::List(FlList::from_iterator_values(p.iter().cloned())))
        }),
        vec![Sample::new("(list 1 2 3 4)", "(1 2 3 4)")]);

        FlFunction::put_in_scope(&*scope, 
        "list",
        "lower-half",
        "Return the lower half of a list (opposite to upper-half). \
                 In case the number of elements is not even, the lower half \
                 has one element less than the upper half.",
        vec![
            Parameter::new_from_spec("list", "The list to split", "EL").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            Ok(Value::List(FlList::lower_half(&p[0].as_list()?)))
        }),
        vec![Sample::new("(lower-half '(1 2 3 4 5 6 7 8 9))", "(1 2 3 4)")]);

        FlFunction::put_in_scope(&*scope, 
        "list",
        "upper-half",
        "Return the upper half of a list (opposite to lower-half). \
                 In case the number of elements is not even, the lower half \
                 has one element less than the upper half.",
        vec![
            Parameter::new_from_spec("list", "The list to split", "EL").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            Ok(Value::List(FlList::upper_half(&p[0].as_list()?)))
        }),
        vec![Sample::new("(upper-half '(1 2 3 4 5 6 7 8 9))", "(5 6 7 8 9)")]);


        FlFunction::put_in_scope(&*scope, 
        "list",
        "remove-last",
        "Remove last element of a list.",
        vec![
            Parameter::new_from_spec("list", "Non empty list.", "EL").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            Ok(Value::List(FlList::remove_last(&p[0].as_list()?)?))
        }),
        vec![Sample::new("(remove-last '(1 2 3 4 5 6))", "(1 2 3 4 5)")]);

        FlFunction::put_in_scope(&*scope, 
        "list",
        "remove-first",
        "Remove first element of a list.",
        vec![
            Parameter::new_from_spec("list", "Non empty list.", "EL").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            Ok(Value::List(FlList::remove_first(&p[0].as_list()?)?))
        }),
        vec![Sample::new("(remove-first '(1 2 3 4 5 6))", "(2 3 4 5 6)")]);

        FlFunction::put_in_scope(&*scope, 
        "list",
        "size",
        "Number of elements.",
        vec![
            Parameter::new_from_spec("list", "list to check", "EL").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            Ok(Value::Integer(FlList::len(&p[0].as_list()?) as i64))
        }),
        vec![Sample::new("(size '(1 2 3 4))", "4")]);

        FlFunction::put_in_scope(&*scope, 
        "list",
        "is-empty",
        "Is this list, string or dict empty (size 0)? Nil is empty, too",
        vec![
            Parameter::new_from_spec("value", "value to check", "E").unwrap(),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            Ok(Value::Boolean(!Engine::evaluate_to_boolean(&p[0], scope)?))
        }),
        vec![
            Sample::new("(is-empty '(1 2 3 4))", "false"), 
            Sample::new("(is-empty '())", "true"), 
            Sample::new("(is-empty \"\")", "true"),
            Sample::new("(is-empty \"foo\")", "false"),
            Sample::new("(is-empty 'some-symbol)", "false"),
            Sample::new("(is-empty 0)", "true"),
            Sample::new("(is-empty 42)", "false"),
            Sample::new("(is-empty 0.0)", "true"),
            Sample::new("(is-empty 3.1415)", "false"),
            ]);

        FlFunction::put_in_scope(&*scope, 
        "list",
        "sub-list",
        "Return a part from the given list, including start, excluding end (counted from 0).",
        vec![
            Parameter::new_from_spec("list", "list.", "EL").unwrap(),
            Parameter::new_from_spec("start", "Start index of elements taken (starting at 0)", "EI").unwrap(),
            Parameter::new_from_spec("end", "Index of first element not in the result list.", "EI").unwrap(),
        ],
        false,
        Box::new(|_scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            Ok(Value::List(FlList::sub_list(
                &p[0].as_list()?, 
                p[1].as_integer()? as isize, 
                p[2].as_integer()? as isize)?))
        }),
        vec![Sample::new("(sub-list '(1 2 3 4 5 6 7 8 9) 2 5)", "(3 4 5)")]);


        FlFunction::put_in_scope(&*scope,
        "list",
        "sort",
        "Sort a list. The comparator is a function with two parameters (left, right). \
              It returns an integer: less than 0 when left < right, 0 when equal, \
              greater than 0 when left > right. The sort is stable.",
        vec![
            Parameter::new_from_spec("comparator", "Function with parameters left and right, returns an integer.", "FE").unwrap(),
            Parameter::new_from_spec("values", "The list to sort.", "LE").unwrap(),
        ],
        false,
        Box::new(|scope: &Arc<dyn Scope>, p: &Vec<Value>|{
            let comparator = p[0].as_function()?;
            if comparator.is_vararg() || comparator.parameter_count() != 2 {
                return Err(FlError::new(format!(
                    "sort: comparator must be a function with exactly two parameters and not vararg, but {} has {} parameter(s){}",
                    comparator.name(),
                    comparator.parameter_count(),
                    if comparator.is_vararg() { " and is vararg" } else { "" }
                )));
            }
            let values: Vec<Value> = p[1].as_list()?.into_iter().collect();
            let sorted = merge_sort(scope, &comparator, values)?;
            Ok(Value::List(FlList::from_vec_values(sorted)))
        }),
        vec![
            Sample::new("(sort (lambda (l r) (- l r)) '(3 1 2))", "(1 2 3)"),
            Sample::new("(sort (lambda (l r) (- r l)) '(3 1 2))", "(3 2 1)"),
            Sample::new("(sort (lambda (l r) (- l r)) '())", "()"),
            Sample::new("(sort (lambda (x) x) '(1 2))", "Error: sort: comparator must be a function with exactly two parameters and not vararg, but lambda has 1 parameter(s)"),
        ]);

}

/// Stable merge sort which propagates errors from the comparator (and never panics
/// on an inconsistent comparator, unlike `slice::sort_by`).
fn merge_sort(scope: &Arc<dyn Scope>, comparator: &Arc<FlFunction>, mut values: Vec<Value>) -> Result<Vec<Value>, FlError> {
    if values.len() <= 1 {
        return Ok(values);
    }
    let right = values.split_off(values.len() / 2);
    let left = merge_sort(scope, comparator, values)?;
    let right = merge_sort(scope, comparator, right)?;
    let mut result = Vec::with_capacity(left.len() + right.len());
    let mut l = left.into_iter().peekable();
    let mut r = right.into_iter().peekable();
    while let (Some(lv), Some(rv)) = (l.peek(), r.peek()) {
        let c = comparator.call(scope, vec![lv.clone(), rv.clone()])?;
        // take from the right only when left > right (keeps the sort stable)
        if evaluate_to_integer(scope, c)? > 0 {
            result.push(r.next().unwrap());
        } else {
            result.push(l.next().unwrap());
        }
    }
    result.extend(l);
    result.extend(r);
    Ok(result)
}

