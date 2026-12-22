use std::collections::HashMap;
use std::sync::Arc;

use crate::ValueTypes;
use crate::interpreter::scope::{MapScope, ScopeEntry};
use crate::{FlError, Value, interpreter::Scope};

pub struct ParameterScope {
    map_scope: MapScope,
    name_to_index: Arc<HashMap<String, usize>>,
    types: Vec<ValueTypes>,
    parameters: Arc<Vec<Value>>,
}

impl ParameterScope {
    pub fn new(
        next: Arc<dyn Scope>,
        name_to_index: Arc<HashMap<String, usize>>,
        types: Vec<ValueTypes>,
        parameters: Arc<Vec<Value>>,
    ) -> Self {
        ParameterScope {
            map_scope: MapScope::new(Some(next)),
            name_to_index,
            types,
            parameters,
        }
    }

    pub fn get(&self, index: usize) -> Value {
        self.parameters[index].clone()
    }

    /// Fail if `key` is a parameter, otherwise run `otherwise`.
    fn reject_parameter<T>(
        &self,
        key: &str,
        otherwise: impl FnOnce() -> Result<T, FlError>,
    ) -> Result<T, FlError> {
        if self.name_to_index.contains_key(key) {
            Err(FlError::new(format!(
                "can't change parameter value {}",
                key
            )))
        } else {
            otherwise()
        }
    }
}

impl Scope for ParameterScope {
    fn next(&self) -> Option<&dyn Scope> {
        self.map_scope.next()
    }

    fn parameter_scope(&self) -> Option<&ParameterScope> {
        Some(self)
    }

    fn map_scope(&self) -> Option<&MapScope> {
        self.next()?.map_scope()
    }

    fn object_scope(&self) -> Option<&MapScope> {
        self.map_scope()
    }

    fn define(&self, key: &str, types: ValueTypes, value: Value) -> Result<(), FlError> {
        self.reject_parameter(key, || self.map_scope.define(key, types, value))
    }

    fn define_global(
        &self,
        key: &str,
        types: ValueTypes,
        value: Value,
    ) -> Result<(), FlError> {
        self.reject_parameter(key, || {
            self.map_scope.define_global(key, types, value)
        })
    }

    fn undefine(&self, key: &str) -> Result<Value, FlError> {
        self.reject_parameter(key, || self.map_scope.undefine(key))
    }

    fn undefine_all(&self) -> Result<(), FlError> {
        self.map_scope.undefine_all()
    }

    fn get(&self, key: &str) -> Value {
        match self.name_to_index.get(key) {
            Some(&index) => self.parameters[index].clone(),
            None => self.map_scope.get(key),
        }
    }

    fn set(&self, key: &str, new_value: Value) -> Result<Value, FlError> {
        self.reject_parameter(key, || self.map_scope.set(key, new_value))
    }

    fn set_local(&self, key: &str, new_value: Value) -> Result<Value, FlError> {
        self.reject_parameter(key, || self.map_scope.set_local(key, new_value))
    }

    fn entries(&self) -> Vec<ScopeEntry> {
        let mut entries: Vec<ScopeEntry> = self
            .name_to_index
            .iter()
            .filter_map(|(name, &index)| {
                self.parameters.get(index).map(|value| ScopeEntry {
                    key: name.clone(),
                    types: self.types[index],
                    value: value.clone(),
                })
            })
            .collect();
        entries.extend(self.map_scope.entries());
        entries
    }

    fn number_of_entries(&self) -> usize {
        self.name_to_index.len() + self.map_scope.number_of_entries()
    }
}
