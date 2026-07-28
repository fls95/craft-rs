use std::fmt;

use crate::callable::{Callable, Instance};

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(f64),
    String(String),
    Callable(Callable),
    Instance(Instance),
    True,
    False,
    Nil,
}

impl Value {
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::False | Value::Nil => false,
            _ => true,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Nil => write!(f, "Nil"),
            Value::True => write!(f, "True"),
            Value::False => write!(f, "False"),
            Value::Number(number) => fmt::Display::fmt(number, f),
            Value::String(string) => fmt::Display::fmt(string, f),
            Value::Instance(instance) => fmt::Display::fmt(instance, f),
            Value::Callable(callable) => fmt::Display::fmt(callable, f),
        }
    }
}
