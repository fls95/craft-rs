use std::{
    cell::RefCell,
    env,
    error::Error,
    fmt, fs,
    io::{self, Write},
    process,
    rc::Rc,
};

use craft_rs::{Environment, Interpreter, Parser, Report, Scanner};

fn main() {
    let args: Vec<String> = env::args().collect();

    match args.len() {
        1 => {
            if let Err(e) = run_prompt() {
                eprintln!("An error has occurred: {e}");
                process::exit(1);
            }
        }
        2 => {
            if let Err(e) = run_file(&args[1]) {
                eprintln!("An error has occurred: {e}");
                process::exit(1);
            }
        }
        _ => {
            eprintln!("Usage: craft-rs [script]");
            // Command line usage error:
            // https://man7.org/linux/man-pages/man3/sysexits.h.3head.html
            process::exit(64);
        }
    }
}

fn run_file(path: &str) -> Result<(), Box<dyn Error>> {
    let source = fs::read_to_string(path)?;
    let environment = Rc::new(RefCell::new(Environment::init()));

    match run(source, environment) {
        Ok(_) => Ok(()),
        Err(e) => Err(Box::new(e)),
    }
}

fn run_prompt() -> Result<(), Box<dyn Error>> {
    let environment = Rc::new(RefCell::new(Environment::init()));

    println!("Welcome to lox");
    loop {
        print!("> ");
        io::stdout().flush()?;

        let mut source = String::new();
        io::stdin().read_line(&mut source)?;

        let _ = run(source, Rc::clone(&environment));
    }
}

#[derive(Debug)]
enum RunError {
    ScannerError,
    ParserError,
    InterpreterError,
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

impl Error for RunError {}

fn run(source: String, environment: Rc<RefCell<Environment>>) -> Result<(), RunError> {
    let tokens = match Scanner::scan(&source) {
        Ok(tokens) => tokens,
        Err(errors) => {
            report_errors(&errors, &source);
            return Err(RunError::ScannerError);
        }
    };

    let statements = match Parser::parse(tokens) {
        Ok(statements) => statements,
        Err(errors) => {
            report_errors(&errors, &source);
            return Err(RunError::ParserError);
        }
    };

    match Interpreter::interpret(statements, environment, &mut io::stdout()) {
        Ok(_) => Ok(()),
        Err(e) => {
            report_errors(&vec![e], &source);
            Err(RunError::InterpreterError)
        }
    }
}

// https://craftinginterpreters.com/scanning.html#error-handling
fn report_errors<E>(errors: &Vec<E>, source: &str)
where
    E: Report,
{
    errors
        .iter()
        .for_each(|e| eprintln!("{}", e.report(source)));
}
