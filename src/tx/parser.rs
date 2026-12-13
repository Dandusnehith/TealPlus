use super::{
    ast::{Expr, FunctionDecl, MatchArm, Parameter, Program, Stmt, StructDecl},
    lexer::{Token, TokenKind},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}:{}: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for ParseError {}

pub fn parse(tokens: Vec<Token>) -> Result<Program, ParseError> {
    Parser::new(tokens).program()
}

struct Parser {
    tokens: Vec<Token>,
    current: usize,
    loop_depth: usize,
    function_depth: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            current: 0,
            loop_depth: 0,
            function_depth: 0,
        }
    }

    fn program(mut self) -> Result<Program, ParseError> {
        let mut statements = Vec::new();
        while !self.at_end() {
            statements.push(self.statement()?);
        }
        Ok(Program { statements })
    }

    fn statement(&mut self) -> Result<Stmt, ParseError> {
        if self.take_symbol("{") {
            return self.block_after_open();
        }
        if self.take_ident("let") || self.take_ident("var") || self.take_ident("const") {
            let declaration = self.previous_ident();
            return self.variable_declaration(declaration);
        }
        if self.take_ident("fn") {
            return Ok(Stmt::Function(self.function_declaration(true)?));
        }
        if self.take_ident("struct") {
            return self.struct_declaration();
        }
        if self.take_ident("enum") {
            return self.enum_declaration();
        }
        if self.take_ident("if") {
            return self.if_statement();
        }
        if self.take_ident("while") {
            return self.while_statement();
        }
        if self.take_ident("for") {
            return self.for_statement();
        }
        if self.take_ident("match") {
            return self.match_statement();
        }
        if self.take_ident("try") {
            return self.try_statement();
        }
        if self.take_ident("return") {
            if self.function_depth == 0 {
                return self.error_here("return is only valid inside a function");
            }
            let value = if self.check_symbol(";") || self.check_symbol("}") {
                None
            } else {
                Some(self.expression()?)
            };
            self.expect_symbol(";", "expected ';' after return statement")?;
            return Ok(Stmt::Return(value));
        }
        if self.take_ident("throw") {
            let error = self.expression()?;
            self.expect_symbol(";", "expected ';' after throw")?;
            return Ok(Stmt::Throw(error));
        }
        if self.take_ident("break") {
            if self.loop_depth == 0 {
                return self.error_here("break is only valid inside a loop");
            }
            self.expect_symbol(";", "expected ';' after break")?;
            return Ok(Stmt::Break);
        }
        if self.take_ident("continue") {
            if self.loop_depth == 0 {
                return self.error_here("continue is only valid inside a loop");
            }
            self.expect_symbol(";", "expected ';' after continue")?;
            return Ok(Stmt::Continue);
        }
        if self.take_ident("pass") {
            self.expect_symbol(";", "expected ';' after pass")?;
            return Ok(Stmt::Pass);
        }
        let expression = self.expression()?;
        self.expect_symbol(";", "expected ';' after expression")?;
        Ok(Stmt::Expression(expression))
    }

    fn variable_declaration(&mut self, keyword: String) -> Result<Stmt, ParseError> {
        let name = self.expect_identifier("expected a variable name")?;
        let type_name = if self.take_symbol(":") {
            Some(self.expect_identifier("expected a type name after ':'")?)
        } else {
            None
        };
        let initializer = if self.take_symbol("=") {
            self.expression()?
        } else if keyword == "var" {
            Expr::Literal(super::ast::Literal::Null)
        } else {
            return self.error_here("expected '=' and an initializer");
        };
        self.expect_symbol(";", "expected ';' after variable declaration")?;
        Ok(Stmt::Let {
            name,
            mutable: keyword == "var",
            type_name,
            initializer,
        })
    }

    fn function_declaration(&mut self, named: bool) -> Result<FunctionDecl, ParseError> {
        let name = if named {
            self.expect_identifier("expected a function name")?
        } else {
            String::new()
        };
        self.expect_symbol("(", "expected '(' before function parameters")?;
        let params = self.parameters()?;
        let return_type = if self.take_symbol("->") {
            Some(self.expect_identifier("expected a return type after '->'")?)
        } else {
            None
        };
        self.expect_symbol("{", "expected '{' before function body")?;
        let previous_loop_depth = self.loop_depth;
        self.loop_depth = 0;
        self.function_depth += 1;
        let body = self.parse_block_statements();
        self.function_depth -= 1;
        self.loop_depth = previous_loop_depth;
        let body = body?;
        Ok(FunctionDecl {
            name,
            params,
            return_type,
            body,
        })
    }

    fn parameters(&mut self) -> Result<Vec<Parameter>, ParseError> {
        let mut parameters = Vec::new();
        if self.take_symbol(")") {
            return Ok(parameters);
        }
        loop {
            let name = self.expect_identifier("expected a parameter name")?;
            let type_name = if self.take_symbol(":") {
                Some(self.expect_identifier("expected a parameter type")?)
            } else {
                None
            };
            parameters.push(Parameter { name, type_name });
            if self.take_symbol(")") {
                break;
            }
            self.expect_symbol(",", "expected ',' between parameters")?;
            if self.take_symbol(")") {
                break;
            }
        }
        Ok(parameters)
    }

    fn struct_declaration(&mut self) -> Result<Stmt, ParseError> {
        let name = self.expect_identifier("expected a struct name")?;
        self.expect_symbol("{", "expected '{' after struct name")?;
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        while !self.check_symbol("}") && !self.at_end() {
            if self.take_ident("fn") {
                methods.push(self.function_declaration(true)?);
            } else {
                let field_name = self.expect_identifier("expected a struct field or method")?;
                self.expect_symbol(":", "expected ':' after struct field name")?;
                let type_name = self.expect_identifier("expected a field type")?;
                self.expect_symbol(";", "expected ';' after struct field")?;
                if fields
                    .iter()
                    .any(|field: &Parameter| field.name == field_name)
                {
                    return self.error_here(format!("duplicate field '{field_name}'"));
                }
                fields.push(Parameter {
                    name: field_name,
                    type_name: Some(type_name),
                });
            }
        }
        self.expect_symbol("}", "expected '}' after struct body")?;
        Ok(Stmt::Struct(StructDecl {
            name,
            fields,
            methods,
        }))
    }

    fn enum_declaration(&mut self) -> Result<Stmt, ParseError> {
        let name = self.expect_identifier("expected an enum name")?;
        self.expect_symbol("{", "expected '{' after enum name")?;
        let mut variants = Vec::new();
        while !self.check_symbol("}") && !self.at_end() {
            let variant = self.expect_identifier("expected an enum variant")?;
            if variants.contains(&variant) {
                return self.error_here(format!("duplicate enum variant '{variant}'"));
            }
            variants.push(variant);
            if !self.take_symbol(",") && !self.check_symbol("}") {
                self.expect_symbol(";", "expected ',' or ';' after enum variant")?;
            }
        }
        self.expect_symbol("}", "expected '}' after enum body")?;
        Ok(Stmt::Enum { name, variants })
    }

    fn if_statement(&mut self) -> Result<Stmt, ParseError> {
        let condition = self.expression()?;
        self.expect_symbol("{", "expected '{' after if condition")?;
        let then_branch = Box::new(self.block_after_open()?);
        let else_branch = if self.take_ident("else") {
            if self.take_ident("if") {
                Some(Box::new(self.if_statement()?))
            } else {
                self.expect_symbol("{", "expected '{' after else")?;
                Some(Box::new(self.block_after_open()?))
            }
        } else {
            None
        };
        Ok(Stmt::If {
            condition,
            then_branch,
            else_branch,
        })
    }

    fn while_statement(&mut self) -> Result<Stmt, ParseError> {
        let condition = self.expression()?;
        self.expect_symbol("{", "expected '{' after while condition")?;
        self.loop_depth += 1;
        let body = self.block_after_open();
        self.loop_depth -= 1;
        Ok(Stmt::While {
            condition,
            body: Box::new(body?),
        })
    }

    fn for_statement(&mut self) -> Result<Stmt, ParseError> {
        let name = self.expect_identifier("expected a loop variable after 'for'")?;
        if !self.take_ident("in") {
            return self.error_here("expected 'in' after loop variable");
        }
        let iterable = self.parse_precedence(3)?;
        self.expect_symbol("{", "expected '{' after for iterable")?;
        self.loop_depth += 1;
        let body = self.block_after_open();
        self.loop_depth -= 1;
        Ok(Stmt::For {
            name,
            iterable,
            body: Box::new(body?),
        })
    }

    fn match_statement(&mut self) -> Result<Stmt, ParseError> {
        let subject = self.expression()?;
        self.expect_symbol("{", "expected '{' after match value")?;
        let mut arms = Vec::new();
        while !self.check_symbol("}") && !self.at_end() {
            if !self.take_ident("case") {
                return self.error_here("expected 'case' in match body");
            }
            let pattern = if self.take_ident("_") {
                None
            } else {
                Some(self.expression()?)
            };
            self.expect_symbol("=>", "expected '=>' after match pattern")?;
            let body = if self.take_symbol("{") {
                self.block_after_open()?
            } else {
                let statement = self.statement()?;
                Stmt::Block(vec![statement])
            };
            arms.push(MatchArm { pattern, body });
        }
        self.expect_symbol("}", "expected '}' after match body")?;
        if arms.iter().filter(|arm| arm.pattern.is_none()).count() > 1 {
            return self.error_here("match may contain only one wildcard case");
        }
        Ok(Stmt::Match { subject, arms })
    }

    fn try_statement(&mut self) -> Result<Stmt, ParseError> {
        self.expect_symbol("{", "expected '{' after try")?;
        let body = Box::new(self.block_after_open()?);
        if !self.take_ident("catch") {
            return self.error_here("expected catch after try block");
        }
        let parenthesized = self.take_symbol("(");
        let error_name = self.expect_identifier("expected an error variable after catch")?;
        if parenthesized {
            self.expect_symbol(")", "expected ')' after catch variable")?;
        }
        self.expect_symbol("{", "expected '{' before catch body")?;
        let handler = Box::new(self.block_after_open()?);
        Ok(Stmt::TryCatch {
            body,
            error_name,
            handler,
        })
    }

    fn block_after_open(&mut self) -> Result<Stmt, ParseError> {
        Ok(Stmt::Block(self.parse_block_statements()?))
    }

    fn parse_block_statements(&mut self) -> Result<Vec<Stmt>, ParseError> {
        let mut statements = Vec::new();
        while !self.check_symbol("}") && !self.at_end() {
            statements.push(self.statement()?);
        }
        self.expect_symbol("}", "expected '}' after block")?;
        Ok(statements)
    }

    fn expression(&mut self) -> Result<Expr, ParseError> {
        self.parse_precedence(1)
    }

    fn parse_precedence(&mut self, minimum: u8) -> Result<Expr, ParseError> {
        let mut left = self.prefix()?;
        loop {
            if self.take_symbol("(") {
                let mut arguments = Vec::new();
                if !self.take_symbol(")") {
                    loop {
                        arguments.push(self.parse_precedence(1)?);
                        if self.take_symbol(")") {
                            break;
                        }
                        self.expect_symbol(",", "expected ',' between arguments")?;
                        if self.take_symbol(")") {
                            break;
                        }
                    }
                }
                left = Expr::Call {
                    callee: Box::new(left),
                    arguments,
                };
                continue;
            }
            if self.take_symbol("[") {
                let index = self.expression()?;
                self.expect_symbol("]", "expected ']' after index")?;
                left = Expr::Index {
                    object: Box::new(left),
                    index: Box::new(index),
                };
                continue;
            }
            if self.take_symbol(".") {
                let name = self.expect_identifier("expected a member name after '.'")?;
                left = Expr::Member {
                    object: Box::new(left),
                    name,
                };
                continue;
            }
            if minimum <= 2 && self.take_ident("if") {
                let condition = self.parse_precedence(3)?;
                if !self.take_ident("else") {
                    return self.error_here("expected 'else' in conditional expression");
                }
                let when_false = self.parse_precedence(2)?;
                left = Expr::Conditional {
                    condition: Box::new(condition),
                    when_true: Box::new(left),
                    when_false: Box::new(when_false),
                };
                continue;
            }
            let Some((operator, precedence, right_associative, assignment)) =
                self.current_operator()
            else {
                break;
            };
            if precedence < minimum {
                break;
            }
            self.advance();
            let right = self.parse_precedence(if right_associative {
                precedence
            } else {
                precedence + 1
            })?;
            if assignment {
                if !matches!(
                    left,
                    Expr::Variable(_) | Expr::Member { .. } | Expr::Index { .. }
                ) {
                    return self.error_here("invalid assignment target");
                }
                left = Expr::Assign {
                    target: Box::new(left),
                    operator: operator.to_owned(),
                    value: Box::new(right),
                };
            } else {
                left = Expr::Binary {
                    left: Box::new(left),
                    operator: operator.to_owned(),
                    right: Box::new(right),
                };
            }
        }
        Ok(left)
    }

    fn current_operator(&self) -> Option<(&'static str, u8, bool, bool)> {
        if let TokenKind::Identifier(keyword) = &self.peek().kind {
            return match keyword.as_str() {
                "or" => Some(("or", 3, false, false)),
                "and" => Some(("and", 4, false, false)),
                "in" => Some(("in", 9, false, false)),
                _ => None,
            };
        }
        let TokenKind::Symbol(symbol) = &self.peek().kind else {
            return None;
        };
        Some(match *symbol {
            "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "**=" | "&=" | "|=" | "^=" | "<<=" | ">>=" => {
                (*symbol, 1, true, true)
            }
            "||" => ("or", 3, false, false),
            "&&" => ("and", 4, false, false),
            "|" => ("|", 5, false, false),
            "^" => ("^", 6, false, false),
            "&" => ("&", 7, false, false),
            "==" | "!=" => (*symbol, 8, false, false),
            "<" | "<=" | ">" | ">=" => (*symbol, 9, false, false),
            "<<" | ">>" => (*symbol, 10, false, false),
            "+" | "-" => (*symbol, 11, false, false),
            "*" | "/" | "%" => (*symbol, 12, false, false),
            "**" => (*symbol, 13, true, false),
            _ => return None,
        })
    }

    fn prefix(&mut self) -> Result<Expr, ParseError> {
        if self.take_symbol("!")
            || self.take_symbol("-")
            || self.take_symbol("+")
            || self.take_symbol("~")
        {
            let operator = self.previous_symbol().to_owned();
            return Ok(Expr::Unary {
                operator,
                operand: Box::new(self.parse_precedence(13)?),
            });
        }
        if self.take_ident("not") {
            return Ok(Expr::Unary {
                operator: "not".to_owned(),
                operand: Box::new(self.parse_precedence(8)?),
            });
        }
        if self.take_symbol("(") {
            if self.take_symbol(")") {
                return Ok(Expr::Tuple(Vec::new()));
            }
            let first = self.expression()?;
            if self.take_symbol(",") {
                let mut values = vec![first];
                if !self.check_symbol(")") {
                    loop {
                        values.push(self.expression()?);
                        if !self.take_symbol(",") {
                            break;
                        }
                        if self.check_symbol(")") {
                            break;
                        }
                    }
                }
                self.expect_symbol(")", "expected ')' after tuple")?;
                return Ok(Expr::Tuple(values));
            }
            self.expect_symbol(")", "expected ')' after expression")?;
            return Ok(first);
        }
        if self.take_symbol("[") {
            let mut values = Vec::new();
            if !self.take_symbol("]") {
                values.push(self.expression()?);
                if self.take_ident("for") {
                    let variable = self.expect_identifier("expected a comprehension variable")?;
                    if !self.take_ident("in") {
                        return self.error_here("expected 'in' in list comprehension");
                    }
                    let iterable = self.parse_precedence(3)?;
                    let condition = if self.take_ident("if") {
                        Some(Box::new(self.expression()?))
                    } else {
                        None
                    };
                    self.expect_symbol("]", "expected ']' after list comprehension")?;
                    return Ok(Expr::ListComprehension {
                        value: Box::new(values.remove(0)),
                        variable,
                        iterable: Box::new(iterable),
                        condition,
                    });
                }
                while self.take_symbol(",") && !self.check_symbol("]") {
                    values.push(self.expression()?);
                }
                self.expect_symbol("]", "expected ']' after array literal")?;
            }
            return Ok(Expr::Array(values));
        }
        if self.take_ident("map") {
            return self.map_literal();
        }
        if self.take_ident("set") {
            self.expect_symbol("{", "expected '{' after set")?;
            let mut values = Vec::new();
            if !self.take_symbol("}") {
                loop {
                    values.push(self.expression()?);
                    if self.take_symbol("}") {
                        break;
                    }
                    self.expect_symbol(",", "expected ',' between set values")?;
                    if self.take_symbol("}") {
                        break;
                    }
                }
            }
            return Ok(Expr::Set(values));
        }
        if self.take_ident("fn") {
            self.expect_symbol("(", "expected '(' before lambda parameters")?;
            let params = self.parameters()?;
            self.expect_symbol("{", "expected '{' before lambda body")?;
            let previous_loop_depth = self.loop_depth;
            self.loop_depth = 0;
            self.function_depth += 1;
            let body = self.parse_block_statements();
            self.function_depth -= 1;
            self.loop_depth = previous_loop_depth;
            let body = body?;
            return Ok(Expr::Lambda { params, body });
        }
        if let Some(literal) = self.peek().literal() {
            self.advance();
            return Ok(Expr::Literal(literal));
        }
        if let TokenKind::Identifier(name) = self.peek().kind.clone() {
            self.advance();
            return Ok(Expr::Variable(name));
        }
        self.error_here("expected an expression")
    }

    fn map_literal(&mut self) -> Result<Expr, ParseError> {
        self.expect_symbol("{", "expected '{' after map")?;
        let mut entries = Vec::new();
        if !self.take_symbol("}") {
            loop {
                let key = match &self.peek().kind {
                    TokenKind::String(key) => key.clone(),
                    TokenKind::Identifier(key) => key.clone(),
                    _ => return self.error_here("map keys must be identifiers or strings"),
                };
                self.advance();
                self.expect_symbol(":", "expected ':' after map key")?;
                let value = self.expression()?;
                if entries.iter().any(|(existing, _)| existing == &key) {
                    return self.error_here(format!("duplicate map key '{key}'"));
                }
                entries.push((key, value));
                if self.take_symbol("}") {
                    break;
                }
                self.expect_symbol(",", "expected ',' between map entries")?;
                if self.take_symbol("}") {
                    break;
                }
            }
        }
        Ok(Expr::Map(entries))
    }

    fn take_ident(&mut self, identifier: &str) -> bool {
        if matches!(&self.peek().kind, TokenKind::Identifier(value) if value == identifier) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn take_symbol(&mut self, symbol: &str) -> bool {
        if matches!(self.peek().kind, TokenKind::Symbol(value) if value == symbol) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn check_symbol(&self, symbol: &str) -> bool {
        matches!(self.peek().kind, TokenKind::Symbol(value) if value == symbol)
    }

    fn expect_symbol(&mut self, symbol: &str, message: &str) -> Result<(), ParseError> {
        if self.take_symbol(symbol) {
            Ok(())
        } else {
            self.error_here(format!("{message}; found {}", self.peek().description()))
        }
    }

    fn expect_identifier(&mut self, message: &str) -> Result<String, ParseError> {
        match self.peek().kind.clone() {
            TokenKind::Identifier(name) => {
                self.advance();
                Ok(name)
            }
            _ => self.error_here(format!("{message}; found {}", self.peek().description())),
        }
    }

    fn previous_ident(&self) -> String {
        match &self.tokens[self.current - 1].kind {
            TokenKind::Identifier(name) => name.clone(),
            _ => unreachable!(),
        }
    }

    fn previous_symbol(&self) -> &'static str {
        match self.tokens[self.current - 1].kind {
            TokenKind::Symbol(symbol) => symbol,
            _ => unreachable!(),
        }
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.current.min(self.tokens.len() - 1)]
    }

    fn advance(&mut self) -> &Token {
        if !self.at_end() {
            self.current += 1;
        }
        &self.tokens[self.current - 1]
    }

    fn at_end(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }

    fn error_here<T>(&self, message: impl Into<String>) -> Result<T, ParseError> {
        Err(ParseError {
            line: self.peek().line,
            column: self.peek().column,
            message: message.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::parse;
    use crate::tx::lexer::lex;

    fn parses(source: &str) -> Result<(), String> {
        parse(lex(source).map_err(|error| error.to_string())?)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    #[test]
    fn rejects_loop_control_and_return_outside_functions() {
        assert!(parses("break;").is_err());
        assert!(parses("continue;").is_err());
        assert!(parses("return 1;").is_err());
    }

    #[test]
    fn loop_control_is_valid_inside_loops_but_not_nested_functions() {
        assert!(parses("fn work() { while true { break; } }").is_ok());
        assert!(parses("while true { fn work() { break; } }").is_err());
    }
}
