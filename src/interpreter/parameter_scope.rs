use std::collections::HashMap;
use std::sync::Arc;

use crate::interpreter::scope::{MapScope, ScopeEntry};
use crate::{FlError, Value, interpreter::Scope};

pub struct ParameterScope {
    map_scope: MapScope,
    name_to_index: Arc<HashMap<String, usize>>,
    parameters: Vec<Value>,
}

impl ParameterScope {
    pub fn new(
        next: Arc<dyn Scope>,
        name_to_index: Arc<HashMap<String, usize>>,
        parameters: Vec<Value>,
    ) -> Self {
        ParameterScope {
            map_scope: MapScope::new(Some(next)),
            name_to_index,
            parameters,
        }
    }

    pub fn get(&self, index: usize) -> Value {
        self.parameters[index].clone()
    }
}

impl Scope for ParameterScope {
    fn get_next(&self) -> Option<Arc<dyn Scope>> {
        self.map_scope.get_next()
    }

    fn get_parameter_scope(&self) -> Option<&ParameterScope> {
        Some(self)
    }

    fn get(&self, key: &str) -> Value {
        match self.name_to_index.get(key) {
            Some(&index) => self.parameters[index].clone(),
            None => self.map_scope.get(key),
        }
    }

    fn put(&self, key: &str, value: Value) -> Result<Value, FlError> {
        match self.name_to_index.get(key) {
            Some(_) => Err(FlError::new(format!(
                "can't change parameter value {}",
                key
            ))),
            None => self.map_scope.put(key, value),
        }
    }

    fn replace(&self, key: &str, new_value: Value) -> Result<Value, FlError> {
        match self.name_to_index.get(key) {
            Some(_) => Err(FlError::new(format!(
                "can't change parameter value {}",
                key
            ))),
            None => self.map_scope.replace(key, new_value),
        }
    }

    fn replace_local(&self, key: &str, new_value: Value) -> Result<Value, FlError> {
        match self.name_to_index.get(key) {
            Some(_) => Err(FlError::new(format!(
                "can't change parameter value {}",
                key
            ))),
            None => self.map_scope.replace_local(key, new_value),
        }
    }

    fn define(&self, key: &str, value: Value) -> Result<Value, FlError> {
        match self.name_to_index.get(key) {
            Some(_) => Err(FlError::new(format!(
                "can't change parameter value {}",
                key
            ))),
            None => self.map_scope.define(key, value),
        }
    }

    fn entries(&self) -> Vec<ScopeEntry> {
        let mut entries: Vec<ScopeEntry> = self
            .name_to_index
            .iter()
            .filter_map(|(name, &index)| {
                self.parameters.get(index).map(|value| ScopeEntry {
                    key: name.clone(),
                    value: value.clone(),
                })
            })
            .collect();
        entries.extend(self.map_scope.entries());
        entries
    }
}
