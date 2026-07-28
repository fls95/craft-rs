use std::{cell::RefCell, io::Write, rc::Rc};

use craft_rs::{Environment, Interpreter, Parser, Scanner};

pub fn run<W>(source: &str, output: &mut W)
where
    W: Write,
{
    let tokens = Scanner::scan(source).unwrap();
    let statements = Parser::parse(tokens).unwrap();
    let environment = Rc::new(RefCell::new(Environment::init()));

    Interpreter::interpret(statements, environment, output).unwrap();
}

pub fn expect(output: &[u8], expected: &str) {
    let printed = str::from_utf8(output).unwrap();

    assert_eq!(printed, expected);
}
