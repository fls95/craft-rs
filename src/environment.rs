use std::{cell::RefCell, collections::HashMap, ops::Deref, rc::Rc};

use crate::value::Value;

type EnvironmentValues = HashMap<String, Rc<RefCell<Value>>>;

#[derive(Debug, Clone, PartialEq)]
pub enum Environment {
    GlobalEnvironment {
        values: EnvironmentValues,
    },
    LocalEnvironment {
        values: EnvironmentValues,
        enclosing: Rc<RefCell<Environment>>,
    },
}

impl Environment {
    pub fn init() -> Environment {
        Environment::GlobalEnvironment {
            values: HashMap::new(),
        }
    }

    pub fn from(environment: Rc<RefCell<Environment>>) -> Environment {
        Environment::LocalEnvironment {
            values: HashMap::new(),
            enclosing: environment,
        }
    }

    pub fn snapshot_from(environment: &Environment) -> Environment {
        match environment {
            Environment::GlobalEnvironment { values } => {
                let snapshot = Environment::GlobalEnvironment {
                    values: values.clone(),
                };

                snapshot
            }
            Environment::LocalEnvironment { values, enclosing } => {
                // Take snapshots walking up the chain of environments.
                // Any declarations below our snapshot should not be captured.
                let enclosing = Rc::new(RefCell::new(Environment::snapshot_from(
                    enclosing.borrow().deref(),
                )));

                let snapshot = Environment::LocalEnvironment {
                    values: values.clone(),
                    enclosing,
                };

                snapshot
            }
        }
    }

    pub fn define(&mut self, key: String, value: Value) {
        let value = Rc::new(RefCell::new(value));

        match self {
            Environment::GlobalEnvironment { values } => {
                values.insert(key, value);
            }
            Environment::LocalEnvironment { values, .. } => {
                values.insert(key, value);
            }
        }
    }

    pub fn assign(&self, key: &str, value: Value) -> Result<(), String> {
        let ref_value = match self {
            Environment::GlobalEnvironment { values } => {
                let Some(ref_value) = values.get(key) else {
                    return Err(format!("Trying to assign to undefined variable \"{key}\""));
                };

                ref_value
            }
            Environment::LocalEnvironment { values, enclosing } => {
                let Some(ref_value) = values.get(key) else {
                    return enclosing.borrow().assign(key, value);
                };

                ref_value
            }
        };

        *ref_value.borrow_mut() = value;

        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        let ref_value = match self {
            Environment::GlobalEnvironment { values } => {
                let Some(ref_value) = values.get(key) else {
                    return None;
                };

                ref_value
            }
            Environment::LocalEnvironment { values, enclosing } => {
                let Some(ref_value) = values.get(key) else {
                    return enclosing.borrow().get(key);
                };

                ref_value
            }
        };

        Some(ref_value.borrow().clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global() {
        let mut env = Environment::init();
        env.define("test".to_string(), Value::Nil);

        let env = env;
        env.assign("test", Value::Number(3.0)).unwrap();

        let value = env.get("test").unwrap();
        let expected = Value::Number(3.0);

        assert_eq!(value, expected);
    }

    #[test]
    fn local() {
        let mut global_env = Environment::init();
        global_env.define("global".to_string(), Value::Number(3.0));

        let global_env = Rc::new(RefCell::new(global_env));
        let mut local_env = Environment::from(Rc::clone(&global_env));
        local_env.define("local".to_string(), Value::Nil);

        assert_eq!(global_env.borrow().get("local"), None);

        let local_env = local_env;
        local_env.assign("local", Value::Number(9.0)).unwrap();

        let local_env = Rc::new(RefCell::new(local_env));
        let mut nested_env = Environment::from(Rc::clone(&local_env));
        nested_env.define("nested".to_string(), Value::Number(12.0));

        assert_eq!(local_env.borrow().get("nested"), None);

        let global_value = nested_env.get("global").unwrap();
        let expected_global_value = Value::Number(3.0);

        assert_eq!(global_value, expected_global_value);

        let local_value = nested_env.get("local").unwrap();
        let expected_local_value = Value::Number(9.0);

        assert_eq!(local_value, expected_local_value);

        let nested_value = nested_env.get("nested").unwrap();
        let expected_nested_value = Value::Number(12.0);

        assert_eq!(nested_value, expected_nested_value);

        local_env.borrow().assign("global", Value::True).unwrap();
        nested_env.assign("local", Value::False).unwrap();

        assert_eq!(global_env.borrow().get("global"), Some(Value::True));
        assert_eq!(local_env.borrow().get("local"), Some(Value::False))
    }

    #[test]
    fn snapshot() {
        let mut global_env = Environment::init();
        global_env.define("global_before".to_string(), Value::Number(3.0));

        let mut global_snapshot = Environment::snapshot_from(&global_env);

        global_env.define("global_after".to_string(), Value::True);

        assert_eq!(global_env.get("global_after"), Some(Value::True));

        assert_eq!(
            global_snapshot.get("global_before"),
            Some(Value::Number(3.0))
        );
        assert_eq!(global_snapshot.get("global_after"), None);

        global_snapshot.define("snapshot_only".to_string(), Value::True);

        assert_eq!(global_snapshot.get("snapshot_only"), Some(Value::True));
        assert_eq!(global_env.get("snapshot_only"), None);

        global_snapshot
            .assign("global_before", Value::Number(12.0))
            .unwrap();

        assert_eq!(
            global_snapshot.get("global_before"),
            Some(Value::Number(12.0))
        );
        assert_eq!(global_env.get("global_before"), Some(Value::Number(12.0)));

        let global_env = Rc::new(RefCell::new(global_env));
        let mut local_env = Environment::from(Rc::clone(&global_env));
        local_env.define("local_before".to_string(), Value::Number(3.0));

        let local_snapshot = Environment::snapshot_from(&local_env);

        local_env.define("local_after".to_string(), Value::True);

        assert_eq!(local_env.get("local_after"), Some(Value::True));

        assert_eq!(local_snapshot.get("local_before"), Some(Value::Number(3.0)));
        assert_eq!(local_snapshot.get("local_after"), None);

        assert_eq!(
            local_snapshot.get("global_before"),
            Some(Value::Number(12.0))
        );
        // Now it must exist, because this snapshot was created after.
        assert_eq!(local_snapshot.get("global_after"), Some(Value::True));

        local_snapshot.assign("local_before", Value::True).unwrap();
        local_snapshot.assign("global_before", Value::True).unwrap();

        assert_eq!(local_snapshot.get("local_before"), Some(Value::True));
        assert_eq!(local_snapshot.get("global_before"), Some(Value::True));

        assert_eq!(local_env.get("local_before"), Some(Value::True));
        assert_eq!(global_env.borrow().get("global_before"), Some(Value::True));

        global_env
            .borrow_mut()
            .define("new_global_after".to_string(), Value::Number(3.0));

        assert_eq!(local_snapshot.get("new_global_after"), None);
        assert_eq!(
            global_env.borrow().get("new_global_after"),
            Some(Value::Number(3.0))
        );
    }
}
