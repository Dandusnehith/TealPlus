mod ast;
mod interpreter;
mod lexer;
mod parser;

pub use interpreter::{RunResult, run};

pub fn check(source: &str) -> Result<(), String> {
    let tokens = lexer::lex(source).map_err(|error| error.to_string())?;
    parser::parse(tokens)
        .map(|_| ())
        .map_err(|error| error.to_string())
}
