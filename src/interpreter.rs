use std::{cell::RefCell, fmt, io::Write, rc::Rc};

use crate::{
    environment::Environment,
    report::{Position, Report},
    stmt::Stmt,
};

#[derive(Debug)]
pub enum InterpreterErrorKind {
    // Stmt.
    PrintError,
    CannotExtendValue,

    // Expr.
    AdditionExpectsNumbersOrStrings,
    CalleeNotCallable,
    ClassHasNoSuperclass,
    LeftAndRightNotNumbers,
    MinusPrecedesNumbers,
    NotAnInstance,
    SuperOutsideInstance,
    ThisOutsideInstance,
    UndefinedPropertyReading,
    UndefinedVariableReading,
    UndefinedVariableAssignment,

    // Callable.
    ArityMismatch,
    InvalidConstructorReturnValue,
}

#[derive(Debug)]
pub struct InterpreterError {
    pub pos: usize,
    pub kind: InterpreterErrorKind,
    pub what: String,
}

impl Position for InterpreterError {
    fn get_pos(&self) -> usize {
        self.pos
    }
}

impl fmt::Display for InterpreterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.what)
    }
}

impl Report for InterpreterError {}

pub struct Interpreter;

impl Interpreter {
    // Environment, we want:
    // - Something that can be mutated (because we need to modify the hash map).
    // - Something that can be shared (because of recursion).
    pub fn interpret<W>(
        statements: Vec<Stmt>,
        environment: Rc<RefCell<Environment>>,
        output: &mut W,
    ) -> Result<(), InterpreterError>
    where
        W: Write,
    {
        for stmt in statements.iter() {
            stmt.interpret(Rc::clone(&environment), output)?;
        }

        Ok(())
    }
}
