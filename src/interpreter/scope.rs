use crate::interpreter::function::Parameter;
use crate::interpreter::parameter_scope::ParameterScope;
use crate::{FlError, Value, ValueType, ValueTypes};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// A key value mapping of a scope, as returned by [`Scope::entries`].
#[derive(Debug, Clone, PartialEq)]
pub struct ScopeEntry {
    pub key: String,
    pub types: ValueTypes,
    pub value: Value,
}

pub trait Scope: Send + Sync {
    /// Get next Scope in chain (if there is a next).
    fn next(&self) -> Option<&dyn Scope>;

    /// If this is a ParameterScope, return it. Otherwise search the chain up.
    fn parameter_scope(&self) -> Option<&ParameterScope>;

    /// If this is a MapScope, return it. Otherwise return the nearest MapScope up the chain.
    fn map_scope(&self) -> Option<&MapScope>;

    /// Try to find the scope of the object we are running in. In case we art not in a
    /// suitable scope, fall back to other scope, e.g. global scope.
    /// Details:
    /// If this is the global scope (no next), return it.
    /// If it is a parameter scope, return the nearest MapScope up the chain.
    /// In case there is no MapScope, return None.
    /// If this is a MapScope (e.g. an inner scope in a function), walk up to the next
    /// ParameterScope and then to the nearest MapScope above it.
    fn object_scope(&self) -> Option<&MapScope>;

    /// Define a value in this scope.
    /// Returns an error when this scope already has a mapping for the key.
    /// types determines which values are allowed.
    fn define(&self, key: &str, types: ValueTypes, value: Value) -> Result<(), FlError>;

    /// Define a value in top / outermost scope.
    /// Returns an error when the scope already has a mapping for the key.
    /// types determines which values are allowed.
    fn define_global(&self, key: &str, value_types: ValueTypes, value: Value) -> Result<(), FlError>;

    /// Remove a value in this scope.
    /// Returns an Error if there is no mapping in the whole chain.
    fn undefine(&self, key: &str) -> Result<Value, FlError>;

    /// Remove all values in this scope.
    /// In parameter scopes does not remove the parameters.
    fn undefine_all(&self) -> Result<(), FlError>;

    /// Lookup a symbol, if not found in this scope, walk chain of scopes.
    /// Returns Value::Nil if key is not found in the whole chain.
    fn get(&self, key: &str) -> Value;

    /// Replace a value in this scope, if not there, search through scope chain until
    /// value is found. Returns an Error if there is no mapping in the whole chain
    /// or if the type is not compatible with the ValueTypes given by define / define_global.
    /// Returns the old mapping for this key.
    fn set(&self, key: &str, new_value: Value) -> Result<Value, FlError>;

    /// Replace a value in this scope without walking up the chain.
    /// Returns the old mapping for this key. Returns an Error if there is no mapping in the whole chain
    /// or if the type is not compatible with the ValueTypes given by define / define_global.
    fn set_local(&self, key: &str, new_value: Value) -> Result<Value, FlError>;

    /// Snapshot of the mappings in this scope only (the chain is not walked),
    /// sorted by key.
    fn entries(&self) -> Vec<ScopeEntry>;

    /// The number of entries in this scope (without parents).
    /// For a ParameterScope it's the number of parameters plus additional Mappings.
    fn number_of_entries(&self) -> usize;
}

struct MapNode {
    types: ValueTypes,
    value: Value,
}

/// A Scope backed by a HashMap. The map is protected by a RwLock (interior mutability),
/// so all Scope methods work with a shared reference and the scope can be shared via Arc.
/// Value::Nil is never stored in the map.
pub struct MapScope {
    next: Option<Arc<dyn Scope>>,
    map: RwLock<HashMap<String, RwLock<MapNode>>>,
}

impl std::fmt::Debug for MapScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MapScope")
    }
}

impl MapScope {
    pub fn new(next: Option<Arc<dyn Scope>>) -> Self {
        MapScope {
            next,
            map: RwLock::new(HashMap::new()),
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
    /// In case of no letter provided (except E), all types are allowed.
    /// Letters are case insensitive. An unknown letter is an error.
    pub fn type_from_spec(type_spec: impl AsRef<str>) -> Result<ValueTypes, FlError> {
        let mut types = ValueTypes::NONE;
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
                _ => {
                    return Err(FlError::new(format!(
                        "Unknown letter '{}' in type spec",
                        letter
                    )));
                }
            };
            types = types | value_type;
        }
        if types == ValueTypes::NONE {
            types = ValueTypes::ALL;
        }
        Ok(types)
    }

    /// Replace the mapping for key in this scope only. Returns None when there is no
    /// mapping for the key.
    fn replace_in_map(&self, key: &str, new_value: Value) -> Result<Option<Value>, FlError> {
        let map = self.map.read().expect("scope lock poisoned");
        match map.get(key) {
            None => Ok(None),
            Some(rw_node) => {
                let mut node = rw_node.write().expect("node lock poisened");
                Parameter::check(node.types, key, &new_value)?;
                let old_value = std::mem::replace(&mut node.value, new_value);
                Ok(Some(old_value))
            }
        }
    }

    fn no_mapping(key: &str) -> FlError {
        FlError::new(format!("No mapping for \"{}\"", key))
    }
}

impl Scope for MapScope {
    fn next(&self) -> Option<&dyn Scope> {
        self.next.as_deref()
    }

    fn parameter_scope(&self) -> Option<&ParameterScope> {
        self.next.as_ref()?.parameter_scope()
    }

    fn map_scope(&self) -> Option<&MapScope> {
        Some(self)
    }

    fn object_scope(&self) -> Option<&MapScope> {
        match self.parameter_scope() {
            // Inner scope of a function: continue above the function's parameter scope.
            Some(parameter_scope) => parameter_scope.object_scope(),
            // No function in the chain: this scope is the global / object scope itself.
            None => Some(self),
        }
    }

    fn define(&self, key: &str, types: ValueTypes, value: Value) -> Result<(), FlError> {
        Parameter::check(types, key, &value)?;
        let mut map = self.map.write().expect("scope lock poisoned");
        if map.contains_key(key) {
            return Err(FlError::new(format!(
                "\"{}\" is already defined in scope",
                key
            )));
        }
        let node = MapNode {
            types,
            value,
        };
        map.insert(String::from(key), RwLock::new(node));

        Ok(())
    }

    fn define_global(&self, key: &str, value_types: ValueTypes, value: Value) -> Result<(), FlError> {
        // Walk up the chain until the outermost (global) scope is reached.
        let mut global: &dyn Scope = self;
        while let Some(next) = global.next() {
            global = next;
        }
        global.define(key, value_types, value)
    }

    fn undefine(&self, key: &str) -> Result<Value, FlError> {
        let removed = self
            .map
            .write()
            .expect("scope lock poisoned")
            .remove(key);
        match removed {
            Some(node) => Ok(node.into_inner().expect("node lock poisoned").value),
            None => {
                match self.next() {
                    Some(next) => next.undefine(key),
                    None => Err(Self::no_mapping(key)),
                }
            }
        }
    }

    fn undefine_all(&self) -> Result<(), FlError> {
        self.map.write().expect("scope lock poisoned").clear();
        Ok(())
    }

    fn get(&self, key: &str) -> Value {
        let local = {
            let map = self.map.read().expect("scope lock poisoned");
            map.get(key)
                .map(|rw_node| rw_node.read().expect("node lock poisoned").value.clone())
        };
        match (local, &self.next) {
            (Some(value), _) => value.clone(),
            (None, Some(next)) => next.get(key),
            (None, None) => Value::Nil,
        }
    }

    fn set(&self, key: &str, new_value: Value) -> Result<Value, FlError> {
        // Try locally first (includes the type check against the MapNode's types).
        // The locks are released before the next scope is asked.
        match self.replace_in_map(key, new_value.clone())? {
            Some(old) => Ok(old),
            None => match self.next() {
                Some(next) => next.set(key, new_value),
                None => Err(Self::no_mapping(key)),
            },
        }
    }

    fn set_local(&self, key: &str, new_value: Value) -> Result<Value, FlError> {
        self.replace_in_map(key, new_value)?
            .ok_or_else(|| Self::no_mapping(key))
    }

    fn entries(&self) -> Vec<ScopeEntry> {
        let entries: Vec<ScopeEntry> = self
            .map
            .read()
            .expect("scope lock poisoned")
            .iter()
            .map(|(key, node)| {
                let read_node = node.read().expect("node lock poisened");
            ScopeEntry {
                key: key.clone(),
                types: read_node.types,
                value: read_node.value.clone(),
            }})
            .collect();
        entries
    }

    fn number_of_entries(&self) -> usize {
        self.map.read().expect("scope lock poisoned").len()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn int(i: i64) -> Value {
        Value::Integer(i)
    }

    fn define_untyped(scope: &dyn Scope, key: &str, value: Value) {
        scope.define(key, ValueTypes::ALL, value).unwrap();
    }

    #[test]
    fn object_scope_of_map_scopes() {
        let global = Arc::new(MapScope::new(None));
        let local = MapScope::new(Some(global.clone()));
        assert!(std::ptr::eq(global.as_ref(), global.object_scope().unwrap()));
        assert!(std::ptr::eq(&local, local.object_scope().unwrap()));
    }

    #[test]
    fn object_scope_is_nearest_map_scope() {
        let global = Arc::new(MapScope::new(None));
        let class = Arc::new(MapScope::new(Some(global.clone())));
        let params = ParameterScope::new(class.clone(), Arc::new(HashMap::new()), vec![], Arc::new(vec![]));
        let inner = MapScope::new(Some(Arc::new(params)));
        assert!(std::ptr::eq(class.as_ref(), inner.object_scope().unwrap()));
    }

    #[test]
    fn create() {
        let scope = MapScope::new(None);
        assert!(scope.next().is_none());
        assert_eq!(Value::Nil, scope.get("a"));
    }

    #[test]
    fn define_set_and_get() {
        let scope = MapScope::new(None);
        define_untyped(&scope, "a", int(1));
        assert_eq!(int(1), scope.get("a"));
        assert_eq!(int(1), scope.set("a", int(2)).unwrap());
        assert_eq!(int(2), scope.get("a"));
    }

    #[test]
    fn get_walks_chain() {
        let global = Arc::new(MapScope::new(None));
        define_untyped(global.as_ref(), "a", int(1));
        define_untyped(global.as_ref(), "b", int(2));
        let local = MapScope::new(Some(global.clone()));
        define_untyped(&local, "b", int(3));

        assert_eq!(int(1), local.get("a"));
        assert_eq!(int(3), local.get("b"));
        assert_eq!(int(2), global.get("b"));
        assert_eq!(Value::Nil, local.get("c"));
    }

    #[test]
    fn set_walks_chain() {
        let global = Arc::new(MapScope::new(None));
        define_untyped(global.as_ref(), "a", int(1));
        let local = MapScope::new(Some(global.clone()));

        assert_eq!(Ok(int(1)), local.set("a", int(2)));
        assert_eq!(int(2), global.get("a"));
        assert!(local.map.read().unwrap().is_empty());
    }

    #[test]
    fn set_prefers_local() {
        let global = Arc::new(MapScope::new(None));
        define_untyped(global.as_ref(), "a", int(1));
        let local = MapScope::new(Some(global.clone()));
        define_untyped(&local, "a", int(2));

        assert_eq!(Ok(int(2)), local.set("a", int(3)));
        assert_eq!(int(3), local.get("a"));
        assert_eq!(int(1), global.get("a"));
    }

    #[test]
    fn set_missing_is_error() {
        let global = Arc::new(MapScope::new(None));
        let local = MapScope::new(Some(global));
        assert!(local.set("a", int(1)).is_err());
        assert_eq!(Value::Nil, local.get("a"));
    }

    #[test]
    fn set_checks_type() {
        let global = Arc::new(MapScope::new(None));
        global
            .define("a", MapScope::type_from_spec("I").unwrap(), int(1))
            .unwrap();
        let local = MapScope::new(Some(global.clone()));

        assert!(local.set("a", Value::Nil).is_err());
        assert_eq!(int(1), global.get("a"));
        assert_eq!(Ok(int(1)), local.set("a", int(2)));
    }

    #[test]
    fn define_checks_type() {
        let scope = MapScope::new(None);
        let types = MapScope::type_from_spec("I").unwrap();
        assert!(scope.define("a", types, Value::Nil).is_err());
        assert_eq!(Value::Nil, scope.get("a"));
    }

    #[test]
    fn set_local_does_not_walk_chain() {
        let global = Arc::new(MapScope::new(None));
        define_untyped(global.as_ref(), "a", int(1));
        let local = MapScope::new(Some(global.clone()));

        assert!(local.set_local("a", int(2)).is_err());
        assert_eq!(int(1), global.get("a"));

        define_untyped(&local, "a", int(3));
        assert_eq!(Ok(int(3)), local.set_local("a", int(4)));
        assert_eq!(int(4), local.get("a"));
    }

    #[test]
    fn define() {
        let global = Arc::new(MapScope::new(None));
        define_untyped(global.as_ref(), "a", int(1));
        let local = MapScope::new(Some(global.clone()));

        // Shadowing a mapping of an outer scope is allowed.
        assert!(local.define("a", ValueTypes::ALL, int(2)).is_ok());
        assert_eq!(int(2), local.get("a"));
        assert_eq!(int(1), global.get("a"));

        // Defining twice in the same scope is not.
        assert!(local.define("a", ValueTypes::ALL, int(3)).is_err());
        assert_eq!(int(2), local.get("a"));
    }

    #[test]
    fn define_global_goes_to_outermost_scope() {
        let global = Arc::new(MapScope::new(None));
        let middle = Arc::new(MapScope::new(Some(global.clone())));
        let local = MapScope::new(Some(middle.clone()));

        local.define_global("g", ValueTypes::ALL, int(7)).unwrap();
        assert_eq!(int(7), global.get("g"));
        assert!(middle.map.read().unwrap().is_empty());
        assert!(local.map.read().unwrap().is_empty());

        // Without a parent it defines locally.
        global.define_global("h", ValueTypes::ALL, int(8)).unwrap();
        assert_eq!(int(8), global.get("h"));
    }

    #[test]
    fn undefine() {
        let global = Arc::new(MapScope::new(None));
        define_untyped(global.as_ref(), "a", int(1));
        let local = MapScope::new(Some(global.clone()));
        define_untyped(&local, "b", int(2));

        assert!(local.undefine("b").is_ok());
        assert_eq!(Value::Nil, local.get("b"));
        // Walks the chain.
        assert!(local.undefine("a").is_ok());
        assert_eq!(Value::Nil, global.get("a"));
        assert!(local.undefine("a").is_err());
    }

    #[test]
    fn undefine_all() {
        let global = Arc::new(MapScope::new(None));
        define_untyped(global.as_ref(), "a", int(1));
        let local = MapScope::new(Some(global.clone()));
        define_untyped(&local, "b", int(2));

        assert!(local.undefine_all().is_ok());
        assert!(local.entries().is_empty());
        assert_eq!(int(1), local.get("a"));
    }

    #[test]
    fn entries() {
        let global = Arc::new(MapScope::new(None));
        define_untyped(global.as_ref(), "x", int(9));
        let local = MapScope::new(Some(global.clone()));
        assert!(local.entries().is_empty());

        define_untyped(&local, "a", int(1));

        let entries = local.entries();
        assert_eq!(1, entries.len());
        assert_eq!(
            ScopeEntry {
                key: String::from("a"),
                types: ValueTypes::ALL,
                value: int(1)
            },
            entries[0]
        );
    }

    #[test]
    fn shared_between_threads() {
        let scope = Arc::new(MapScope::new(None));
        let handles: Vec<_> = (0..8)
            .map(|i| {
                let scope = scope.clone();
                std::thread::spawn(move || {
                    scope
                        .define(&format!("key{}", i), ValueTypes::ALL, int(i))
                        .unwrap();
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
        for i in 0..8 {
            assert_eq!(int(i), scope.get(&format!("key{}", i)));
        }
    }
}
