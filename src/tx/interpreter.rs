use super::{
    ast::{Expr, FunctionDecl, Literal, Program, Stmt, StructDecl},
    lexer::lex,
    parser::parse,
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    fmt,
    rc::Rc,
};

type EnvironmentRef = Rc<RefCell<Environment>>;

#[derive(Clone)]
enum Value {
    Null,
    Bool(bool),
    Integer(i64),
    Float(f64),
    String(String),
    Array(Rc<RefCell<Vec<Value>>>),
    Tuple(Vec<Value>),
    Set(Rc<RefCell<Vec<Value>>>),
    Map(Rc<RefCell<BTreeMap<String, Value>>>),
    StructType(Rc<StructDecl>, EnvironmentRef),
    EnumType(String, Vec<String>),
    EnumMember(String, String),
    Struct(Rc<RefCell<StructInstance>>),
    Function(Rc<FunctionValue>),
    BoundMethod(Rc<FunctionValue>, Rc<RefCell<StructInstance>>),
    Builtin(Builtin),
    ArrayMethod(ArrayMethod, Rc<RefCell<Vec<Value>>>),
    StringMethod(StringMethod, String),
}

#[derive(Clone)]
struct StructInstance {
    name: String,
    fields: BTreeMap<String, Value>,
    methods: Vec<FunctionDecl>,
    closure: EnvironmentRef,
}

#[derive(Clone)]
struct FunctionValue {
    name: String,
    parameters: Vec<super::ast::Parameter>,
    body: Vec<Stmt>,
    closure: EnvironmentRef,
}

#[derive(Clone, Copy)]
enum Builtin {
    Print,
    Len,
    Str,
    Int,
    Float,
    Bool,
    Type,
    Range,
    Assert,
}

#[derive(Clone, Copy)]
enum ArrayMethod {
    Push,
    Pop,
}

#[derive(Clone, Copy)]
enum StringMethod {
    Upper,
    Lower,
    Contains,
}

struct Binding {
    value: Value,
    mutable: bool,
}

struct Environment {
    values: HashMap<String, Binding>,
    parent: Option<EnvironmentRef>,
}

#[derive(Default)]
struct Flow {
    returned: Option<Value>,
    break_loop: bool,
    continue_loop: bool,
}

#[derive(Debug)]
pub struct RunResult {
    pub output: String,
}

impl fmt::Debug for Value {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{self}")
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Integer(a), Self::Integer(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a == b,
            (Self::Integer(a), Self::Float(b)) | (Self::Float(b), Self::Integer(a)) => {
                (*a as f64) == *b
            }
            (Self::String(a), Self::String(b)) => a == b,
            (Self::Array(a), Self::Array(b)) => *a.borrow() == *b.borrow(),
            (Self::Set(a), Self::Set(b)) => {
                let a = a.borrow();
                let b = b.borrow();
                a.len() == b.len() && a.iter().all(|value| b.contains(value))
            }
            (Self::Tuple(a), Self::Tuple(b)) => a == b,
            (Self::Map(a), Self::Map(b)) => *a.borrow() == *b.borrow(),
            (Self::EnumMember(an, av), Self::EnumMember(bn, bv)) => an == bn && av == bv,
            (Self::Struct(a), Self::Struct(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Null => write!(formatter, "null"),
            Self::Bool(value) => write!(formatter, "{value}"),
            Self::Integer(value) => write!(formatter, "{value}"),
            Self::Float(value) => write!(formatter, "{value}"),
            Self::String(value) => write!(formatter, "{value}"),
            Self::Array(values) => write_sequence(formatter, "[", "]", &values.borrow()),
            Self::Tuple(values) => write_sequence(formatter, "(", ")", values),
            Self::Set(values) => write_sequence(formatter, "set{", "}", &values.borrow()),
            Self::Map(values) => {
                write!(formatter, "map{{")?;
                for (index, (key, value)) in values.borrow().iter().enumerate() {
                    if index > 0 {
                        write!(formatter, ", ")?;
                    }
                    write!(formatter, "\"{key}\": {value}")?;
                }
                write!(formatter, "}}")
            }
            Self::StructType(declaration, _) => write!(formatter, "struct {}", declaration.name),
            Self::EnumType(name, _) => write!(formatter, "enum {name}"),
            Self::EnumMember(name, variant) => write!(formatter, "{name}.{variant}"),
            Self::Struct(instance) => {
                let instance = instance.borrow();
                write!(formatter, "{}{{", instance.name)?;
                for (index, (name, value)) in instance.fields.iter().enumerate() {
                    if index > 0 {
                        write!(formatter, ", ")?;
                    }
                    write!(formatter, "{name}: {value}")?;
                }
                write!(formatter, "}}")
            }
            Self::Function(function) => write!(formatter, "<fn {}>", function.name),
            Self::BoundMethod(function, _) => write!(formatter, "<method {}>", function.name),
            Self::Builtin(_) => write!(formatter, "<built-in function>"),
            Self::ArrayMethod(_, _) | Self::StringMethod(_, _) => {
                write!(formatter, "<built-in method>")
            }
        }
    }
}

fn write_sequence(
    formatter: &mut fmt::Formatter<'_>,
    open: &str,
    close: &str,
    values: &[Value],
) -> fmt::Result {
    write!(formatter, "{open}")?;
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            write!(formatter, ", ")?;
        }
        write!(formatter, "{value}")?;
    }
    write!(formatter, "{close}")
}

pub fn run(source: &str) -> Result<RunResult, String> {
    let tokens = lex(source).map_err(|error| error.to_string())?;
    let program = parse(tokens).map_err(|error| error.to_string())?;
    Interpreter::new().run(program)
}

struct Interpreter {
    globals: EnvironmentRef,
    output: String,
    call_depth: usize,
}

impl Interpreter {
    fn new() -> Self {
        let globals = Environment::new(None);
        for (name, builtin) in [
            ("print", Builtin::Print),
            ("len", Builtin::Len),
            ("str", Builtin::Str),
            ("int", Builtin::Int),
            ("float", Builtin::Float),
            ("bool", Builtin::Bool),
            ("type", Builtin::Type),
            ("range", Builtin::Range),
            ("assert", Builtin::Assert),
        ] {
            globals
                .borrow_mut()
                .define(name, Value::Builtin(builtin), false)
                .expect("fresh global environment accepts built-ins");
        }
        Self {
            globals,
            output: String::new(),
            call_depth: 0,
        }
    }

    fn run(mut self, program: Program) -> Result<RunResult, String> {
        self.execute_statements(&program.statements, self.globals.clone())?;
        Ok(RunResult {
            output: self.output,
        })
    }

    fn execute_statements(
        &mut self,
        statements: &[Stmt],
        environment: EnvironmentRef,
    ) -> Result<Flow, String> {
        for statement in statements {
            let flow = self.execute(statement, environment.clone())?;
            if flow.returned.is_some() || flow.break_loop || flow.continue_loop {
                return Ok(flow);
            }
        }
        Ok(Flow::default())
    }

    fn execute(&mut self, statement: &Stmt, environment: EnvironmentRef) -> Result<Flow, String> {
        match statement {
            Stmt::Let {
                name,
                mutable,
                type_name,
                initializer,
            } => {
                let value = self.evaluate(initializer, environment.clone())?;
                if let Some(type_name) = type_name {
                    ensure_type(&value, type_name)?;
                }
                environment.borrow_mut().define(name, value, *mutable)?;
            }
            Stmt::Function(declaration) => {
                let function = self.function(declaration, environment.clone());
                environment.borrow_mut().define(
                    &declaration.name,
                    Value::Function(function),
                    false,
                )?;
            }
            Stmt::Struct(declaration) => {
                environment.borrow_mut().define(
                    &declaration.name,
                    Value::StructType(Rc::new(declaration.clone()), environment.clone()),
                    false,
                )?;
            }
            Stmt::Enum { name, variants } => {
                environment.borrow_mut().define(
                    name,
                    Value::EnumType(name.clone(), variants.clone()),
                    false,
                )?;
            }
            Stmt::Expression(expression) => {
                self.evaluate(expression, environment)?;
            }
            Stmt::Block(statements) => {
                let scope = Environment::new(Some(environment));
                return self.execute_statements(statements, scope);
            }
            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let condition = self.evaluate(condition, environment.clone())?;
                if truthy(&condition) {
                    return self.execute(then_branch, environment);
                }
                if let Some(else_branch) = else_branch {
                    return self.execute(else_branch, environment);
                }
            }
            Stmt::While { condition, body } => {
                let mut iterations = 0;
                loop {
                    if !truthy(&self.evaluate(condition, environment.clone())?) {
                        return Ok(Flow::default());
                    }
                    if iterations == MAX_LOOP_ITERATIONS {
                        return Err("loop exceeded the 100000 iteration safety limit".to_owned());
                    }
                    iterations += 1;
                    let flow = self.execute(body, environment.clone())?;
                    if flow.returned.is_some() {
                        return Ok(flow);
                    }
                    if flow.break_loop {
                        return Ok(Flow::default());
                    }
                }
            }
            Stmt::For {
                name,
                iterable,
                body,
            } => {
                let values = self.evaluate(iterable, environment.clone())?;
                let values = iterable_values(values)?;
                if values.len() > MAX_LOOP_ITERATIONS {
                    return Err("for loop exceeds the 100000 iteration safety limit".to_owned());
                }
                for value in values {
                    let scope = Environment::new(Some(environment.clone()));
                    scope.borrow_mut().define(name, value, true)?;
                    let flow = self.execute(body, scope)?;
                    if flow.returned.is_some() {
                        return Ok(flow);
                    }
                    if flow.break_loop {
                        break;
                    }
                }
            }
            Stmt::Match { subject, arms } => {
                let subject = self.evaluate(subject, environment.clone())?;
                for arm in arms {
                    if arm
                        .pattern
                        .as_ref()
                        .map(|pattern| self.evaluate(pattern, environment.clone()))
                        .transpose()?
                        .is_none_or(|pattern| pattern == subject)
                    {
                        return self.execute(&arm.body, environment);
                    }
                }
            }
            Stmt::TryCatch {
                body,
                error_name,
                handler,
            } => match self.execute(body, environment.clone()) {
                Ok(flow) => return Ok(flow),
                Err(message) => {
                    let scope = Environment::new(Some(environment));
                    scope
                        .borrow_mut()
                        .define(error_name, Value::String(message), false)?;
                    return self.execute(handler, scope);
                }
            },
            Stmt::Return(value) => {
                return Ok(Flow {
                    returned: Some(
                        value
                            .as_ref()
                            .map(|value| self.evaluate(value, environment))
                            .transpose()?
                            .unwrap_or(Value::Null),
                    ),
                    ..Flow::default()
                });
            }
            Stmt::Throw(value) => {
                return Err(format!(
                    "uncaught exception: {}",
                    self.evaluate(value, environment)?
                ));
            }
            Stmt::Break => {
                return Ok(Flow {
                    break_loop: true,
                    ..Flow::default()
                });
            }
            Stmt::Continue => {
                return Ok(Flow {
                    continue_loop: true,
                    ..Flow::default()
                });
            }
            Stmt::Pass => {}
        }
        Ok(Flow::default())
    }

    fn evaluate(
        &mut self,
        expression: &Expr,
        environment: EnvironmentRef,
    ) -> Result<Value, String> {
        match expression {
            Expr::Literal(literal) => Ok(match literal {
                Literal::Integer(value) => Value::Integer(*value),
                Literal::Float(value) => Value::Float(*value),
                Literal::String(value) => Value::String(value.clone()),
                Literal::Bool(value) => Value::Bool(*value),
                Literal::Null => Value::Null,
            }),
            Expr::Variable(name) => Environment::get(&environment, name),
            Expr::Unary { operator, operand } => {
                let operand = self.evaluate(operand, environment)?;
                match (operator.as_str(), operand) {
                    ("!" | "not", value) => Ok(Value::Bool(!truthy(&value))),
                    ("-", Value::Integer(value)) => value
                        .checked_neg()
                        .map(Value::Integer)
                        .ok_or_else(|| "integer negation overflow".to_owned()),
                    ("-", Value::Float(value)) => Ok(Value::Float(-value)),
                    ("+", value @ (Value::Integer(_) | Value::Float(_))) => Ok(value),
                    ("~", Value::Integer(value)) => Ok(Value::Integer(!value)),
                    (operator, value) => Err(format!(
                        "operator '{operator}' is not defined for {}",
                        value.type_name()
                    )),
                }
            }
            Expr::Binary {
                left,
                operator,
                right,
            } => {
                let left = self.evaluate(left, environment.clone())?;
                if operator == "and" && !truthy(&left) {
                    return Ok(left);
                }
                if operator == "or" && truthy(&left) {
                    return Ok(left);
                }
                let right = self.evaluate(right, environment)?;
                binary(operator, left, right)
            }
            Expr::Conditional {
                condition,
                when_true,
                when_false,
            } => {
                if truthy(&self.evaluate(condition, environment.clone())?) {
                    self.evaluate(when_true, environment)
                } else {
                    self.evaluate(when_false, environment)
                }
            }
            Expr::Assign {
                target,
                operator,
                value,
            } => {
                let value = self.evaluate(value, environment.clone())?;
                let value = if operator == "=" {
                    value
                } else {
                    let existing = self.evaluate(target, environment.clone())?;
                    binary(operator.trim_end_matches('='), existing, value)?
                };
                self.assign(target, value.clone(), environment)?;
                Ok(value)
            }
            Expr::Call { callee, arguments } => {
                let callee = self.evaluate(callee, environment.clone())?;
                let arguments = arguments
                    .iter()
                    .map(|argument| self.evaluate(argument, environment.clone()))
                    .collect::<Result<Vec<_>, _>>()?;
                self.call(callee, arguments)
            }
            Expr::Array(values) => Ok(Value::Array(Rc::new(RefCell::new(
                values
                    .iter()
                    .map(|value| self.evaluate(value, environment.clone()))
                    .collect::<Result<Vec<_>, _>>()?,
            )))),
            Expr::Tuple(values) => Ok(Value::Tuple(
                values
                    .iter()
                    .map(|value| self.evaluate(value, environment.clone()))
                    .collect::<Result<Vec<_>, _>>()?,
            )),
            Expr::Set(values) => {
                let mut unique = Vec::new();
                for value in values {
                    let value = self.evaluate(value, environment.clone())?;
                    if !unique.contains(&value) {
                        unique.push(value);
                    }
                }
                Ok(Value::Set(Rc::new(RefCell::new(unique))))
            }
            Expr::Map(entries) => {
                let mut values = BTreeMap::new();
                for (key, value) in entries {
                    values.insert(key.clone(), self.evaluate(value, environment.clone())?);
                }
                Ok(Value::Map(Rc::new(RefCell::new(values))))
            }
            Expr::ListComprehension {
                value,
                variable,
                iterable,
                condition,
            } => {
                let items = iterable_values(self.evaluate(iterable, environment.clone())?)?;
                if items.len() > MAX_LOOP_ITERATIONS {
                    return Err("comprehension exceeds the 100000 item safety limit".to_owned());
                }
                let mut result = Vec::new();
                for item in items {
                    let scope = Environment::new(Some(environment.clone()));
                    scope.borrow_mut().define(variable, item, false)?;
                    if condition
                        .as_ref()
                        .map(|condition| self.evaluate(condition, scope.clone()))
                        .transpose()?
                        .is_none_or(|condition| truthy(&condition))
                    {
                        result.push(self.evaluate(value, scope)?);
                    }
                }
                Ok(Value::Array(Rc::new(RefCell::new(result))))
            }
            Expr::Index { object, index } => {
                let object = self.evaluate(object, environment.clone())?;
                let index = self.evaluate(index, environment)?;
                index_value(object, index)
            }
            Expr::Member { object, name } => {
                let object = self.evaluate(object, environment)?;
                self.member(object, name)
            }
            Expr::Lambda { params, body } => Ok(Value::Function(Rc::new(FunctionValue {
                name: "<lambda>".to_owned(),
                parameters: params.clone(),
                body: body.clone(),
                closure: environment,
            }))),
        }
    }

    fn assign(
        &mut self,
        target: &Expr,
        value: Value,
        environment: EnvironmentRef,
    ) -> Result<(), String> {
        match target {
            Expr::Variable(name) => Environment::assign(&environment, name, value),
            Expr::Index { object, index } => {
                let object = self.evaluate(object, environment.clone())?;
                let index = self.evaluate(index, environment)?;
                match (object, index) {
                    (Value::Array(array), Value::Integer(index)) => {
                        let mut array = array.borrow_mut();
                        let index = normalized_index(index, array.len())
                            .ok_or_else(|| "array index is out of bounds".to_owned())?;
                        array[index] = value;
                        Ok(())
                    }
                    (Value::Map(map), Value::String(key)) => {
                        map.borrow_mut().insert(key, value);
                        Ok(())
                    }
                    (Value::Map(_), _) => Err("map index must be a string".to_owned()),
                    _ => Err("only arrays and maps support indexed assignment".to_owned()),
                }
            }
            Expr::Member { object, name } => {
                let object = self.evaluate(object, environment)?;
                if let Value::Struct(instance) = object {
                    let mut instance = instance.borrow_mut();
                    let Some(field) = instance.fields.get_mut(name) else {
                        return Err(format!("struct '{}' has no field '{name}'", instance.name));
                    };
                    *field = value;
                    Ok(())
                } else {
                    Err("only struct fields support member assignment".to_owned())
                }
            }
            _ => Err("invalid assignment target".to_owned()),
        }
    }

    fn function(&self, declaration: &FunctionDecl, closure: EnvironmentRef) -> Rc<FunctionValue> {
        Rc::new(FunctionValue {
            name: declaration.name.clone(),
            parameters: declaration.params.clone(),
            body: declaration.body.clone(),
            closure,
        })
    }

    fn member(&self, object: Value, name: &str) -> Result<Value, String> {
        match object {
            Value::StructType(declaration, _) => {
                if declaration.fields.iter().any(|field| field.name == name) {
                    return Err(format!(
                        "struct type '{}' has no static field '{name}'",
                        declaration.name
                    ));
                }
                Err(format!(
                    "struct type '{}' has no static member '{name}'",
                    declaration.name
                ))
            }
            Value::EnumType(enum_name, variants) => {
                if variants.iter().any(|variant| variant == name) {
                    Ok(Value::EnumMember(enum_name, name.to_owned()))
                } else {
                    Err(format!("enum has no variant '{name}'"))
                }
            }
            Value::EnumMember(enum_name, variant) if name == "name" => {
                Ok(Value::String(format!("{enum_name}.{variant}")))
            }
            Value::Struct(instance) => {
                let instance_ref = instance.borrow();
                if let Some(value) = instance_ref.fields.get(name) {
                    return Ok(value.clone());
                }
                if let Some(declaration) = instance_ref
                    .methods
                    .iter()
                    .find(|method| method.name == name)
                {
                    let function = Rc::new(FunctionValue {
                        name: declaration.name.clone(),
                        parameters: declaration.params.clone(),
                        body: declaration.body.clone(),
                        closure: instance_ref.closure.clone(),
                    });
                    return Ok(Value::BoundMethod(function, instance.clone()));
                }
                Err(format!(
                    "struct '{}' has no member '{name}'",
                    instance_ref.name
                ))
            }
            Value::Array(array) => match name {
                "length" | "len" => Ok(Value::Integer(array.borrow().len() as i64)),
                "push" => Ok(Value::ArrayMethod(ArrayMethod::Push, array)),
                "pop" => Ok(Value::ArrayMethod(ArrayMethod::Pop, array)),
                _ => Err(format!("array has no member '{name}'")),
            },
            Value::String(string) => match name {
                "length" | "len" => Ok(Value::Integer(string.chars().count() as i64)),
                "upper" => Ok(Value::StringMethod(StringMethod::Upper, string)),
                "lower" => Ok(Value::StringMethod(StringMethod::Lower, string)),
                "contains" => Ok(Value::StringMethod(StringMethod::Contains, string)),
                _ => Err(format!("string has no member '{name}'")),
            },
            Value::Tuple(values) if name == "length" || name == "len" => {
                Ok(Value::Integer(values.len() as i64))
            }
            Value::Map(map) if name == "length" || name == "len" => {
                Ok(Value::Integer(map.borrow().len() as i64))
            }
            Value::Set(values) if name == "length" || name == "len" => {
                Ok(Value::Integer(values.borrow().len() as i64))
            }
            value => Err(format!("{} has no member '{name}'", value.type_name())),
        }
    }

    fn call(&mut self, callee: Value, arguments: Vec<Value>) -> Result<Value, String> {
        match callee {
            Value::Builtin(builtin) => self.call_builtin(builtin, arguments),
            Value::ArrayMethod(method, array) => match (method, arguments.as_slice()) {
                (ArrayMethod::Push, [value]) => {
                    array.borrow_mut().push(value.clone());
                    Ok(Value::Null)
                }
                (ArrayMethod::Pop, []) => Ok(array.borrow_mut().pop().unwrap_or(Value::Null)),
                (ArrayMethod::Push, _) => Err("array.push expects one argument".to_owned()),
                (ArrayMethod::Pop, _) => Err("array.pop expects no arguments".to_owned()),
            },
            Value::StringMethod(method, string) => match (method, arguments.as_slice()) {
                (StringMethod::Upper, []) => Ok(Value::String(string.to_uppercase())),
                (StringMethod::Lower, []) => Ok(Value::String(string.to_lowercase())),
                (StringMethod::Contains, [Value::String(value)]) => {
                    Ok(Value::Bool(string.contains(value)))
                }
                (StringMethod::Upper | StringMethod::Lower, _) => {
                    Err("string case conversion expects no arguments".to_owned())
                }
                (StringMethod::Contains, _) => {
                    Err("string.contains expects one string argument".to_owned())
                }
            },
            Value::Function(function) => self.call_function(function, None, arguments),
            Value::BoundMethod(function, instance) => {
                self.call_function(function, Some(instance), arguments)
            }
            Value::StructType(declaration, closure) => {
                if arguments.len() != declaration.fields.len() {
                    return Err(format!(
                        "{} expects {} constructor arguments, got {}",
                        declaration.name,
                        declaration.fields.len(),
                        arguments.len()
                    ));
                }
                let mut fields = BTreeMap::new();
                for (field, value) in declaration.fields.iter().zip(arguments) {
                    if let Some(type_name) = &field.type_name {
                        ensure_type(&value, type_name)?;
                    }
                    fields.insert(field.name.clone(), value);
                }
                Ok(Value::Struct(Rc::new(RefCell::new(StructInstance {
                    name: declaration.name.clone(),
                    fields,
                    methods: declaration.methods.clone(),
                    closure,
                }))))
            }
            value => Err(format!("{} is not callable", value.type_name())),
        }
    }

    fn call_function(
        &mut self,
        function: Rc<FunctionValue>,
        instance: Option<Rc<RefCell<StructInstance>>>,
        arguments: Vec<Value>,
    ) -> Result<Value, String> {
        if self.call_depth >= MAX_CALL_DEPTH {
            return Err("function calls exceeded the 64-level safety limit".to_owned());
        }
        if arguments.len() != function.parameters.len() {
            return Err(format!(
                "{} expects {} arguments, got {}",
                function.name,
                function.parameters.len(),
                arguments.len()
            ));
        }
        let scope = Environment::new(Some(function.closure.clone()));
        if let Some(instance) = instance {
            scope
                .borrow_mut()
                .define("this", Value::Struct(instance.clone()), false)?;
            scope
                .borrow_mut()
                .define("self", Value::Struct(instance), false)?;
        }
        for (parameter, value) in function.parameters.iter().zip(arguments) {
            if let Some(type_name) = &parameter.type_name {
                ensure_type(&value, type_name)?;
            }
            scope.borrow_mut().define(&parameter.name, value, false)?;
        }
        self.call_depth += 1;
        let execution = self.execute_statements(&function.body, scope);
        self.call_depth -= 1;
        let flow = execution?;
        Ok(flow.returned.unwrap_or(Value::Null))
    }

    fn call_builtin(&mut self, builtin: Builtin, arguments: Vec<Value>) -> Result<Value, String> {
        match builtin {
            Builtin::Print => {
                let line = arguments
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" ");
                self.output.push_str(&line);
                self.output.push('\n');
                Ok(Value::Null)
            }
            Builtin::Len => match arguments.as_slice() {
                [Value::Array(values)] | [Value::Set(values)] => {
                    Ok(Value::Integer(values.borrow().len() as i64))
                }
                [Value::Tuple(values)] => Ok(Value::Integer(values.len() as i64)),
                [Value::Map(values)] => Ok(Value::Integer(values.borrow().len() as i64)),
                [Value::String(value)] => Ok(Value::Integer(value.chars().count() as i64)),
                [_] => Err("len expects a string, array, tuple, set, or map".to_owned()),
                _ => Err("len expects exactly one argument".to_owned()),
            },
            Builtin::Str => match arguments.as_slice() {
                [value] => Ok(Value::String(value.to_string())),
                _ => Err("str expects exactly one argument".to_owned()),
            },
            Builtin::Int => match arguments.as_slice() {
                [Value::Integer(value)] => Ok(Value::Integer(*value)),
                [Value::Float(value)] if value.is_finite() => Ok(Value::Integer(*value as i64)),
                [Value::String(value)] => value
                    .parse::<i64>()
                    .map(Value::Integer)
                    .map_err(|_| format!("cannot convert '{value}' to int")),
                [_] => Err("int expects a number or an integer string".to_owned()),
                _ => Err("int expects exactly one argument".to_owned()),
            },
            Builtin::Float => match arguments.as_slice() {
                [Value::Integer(value)] => Ok(Value::Float(*value as f64)),
                [Value::Float(value)] => Ok(Value::Float(*value)),
                [Value::String(value)] => value
                    .parse::<f64>()
                    .map(Value::Float)
                    .map_err(|_| format!("cannot convert '{value}' to float")),
                [_] => Err("float expects a number or numeric string".to_owned()),
                _ => Err("float expects exactly one argument".to_owned()),
            },
            Builtin::Bool => match arguments.as_slice() {
                [value] => Ok(Value::Bool(truthy(value))),
                _ => Err("bool expects exactly one argument".to_owned()),
            },
            Builtin::Type => match arguments.as_slice() {
                [value] => Ok(Value::String(value.type_name().to_owned())),
                _ => Err("type expects exactly one argument".to_owned()),
            },
            Builtin::Range => range(arguments),
            Builtin::Assert => match arguments.as_slice() {
                [condition] if truthy(condition) => Ok(Value::Null),
                [Value::Bool(false)] => Err("assertion failed".to_owned()),
                [Value::Bool(_)] => Ok(Value::Null),
                [Value::Bool(true), _] => Ok(Value::Null),
                [Value::Bool(false), message] => Err(format!("assertion failed: {message}")),
                [_, _] => Err("assert expects a boolean condition".to_owned()),
                [_] => Err("assert expects a boolean condition".to_owned()),
                _ => Err("assert expects one or two arguments".to_owned()),
            },
        }
    }
}

const MAX_LOOP_ITERATIONS: usize = 100_000;
const MAX_CALL_DEPTH: usize = 64;

impl Environment {
    fn new(parent: Option<EnvironmentRef>) -> EnvironmentRef {
        Rc::new(RefCell::new(Self {
            values: HashMap::new(),
            parent,
        }))
    }

    fn define(&mut self, name: &str, value: Value, mutable: bool) -> Result<(), String> {
        if self.values.contains_key(name) {
            return Err(format!("'{name}' is already defined in this scope"));
        }
        self.values
            .insert(name.to_owned(), Binding { value, mutable });
        Ok(())
    }

    fn get(environment: &EnvironmentRef, name: &str) -> Result<Value, String> {
        let mut current = Some(environment.clone());
        while let Some(scope) = current {
            let scope = scope.borrow();
            if let Some(binding) = scope.values.get(name) {
                return Ok(binding.value.clone());
            }
            current = scope.parent.clone();
        }
        Err(format!("undefined name '{name}'"))
    }

    fn assign(environment: &EnvironmentRef, name: &str, value: Value) -> Result<(), String> {
        let mut current = Some(environment.clone());
        while let Some(scope) = current {
            let mut scope = scope.borrow_mut();
            if let Some(binding) = scope.values.get_mut(name) {
                if !binding.mutable {
                    return Err(format!("cannot assign to immutable binding '{name}'"));
                }
                binding.value = value;
                return Ok(());
            }
            current = scope.parent.clone();
        }
        Err(format!("undefined name '{name}'"))
    }
}

impl Value {
    fn type_name(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "bool",
            Self::Integer(_) => "int",
            Self::Float(_) => "float",
            Self::String(_) => "string",
            Self::Array(_) => "array",
            Self::Tuple(_) => "tuple",
            Self::Set(_) => "set",
            Self::Map(_) => "map",
            Self::StructType(_, _) => "struct",
            Self::EnumType(_, _) | Self::EnumMember(_, _) => "enum",
            Self::Struct(_) => "struct instance",
            Self::Function(_) | Self::BoundMethod(_, _) => "function",
            Self::Builtin(_) | Self::ArrayMethod(_, _) | Self::StringMethod(_, _) => "function",
        }
    }
}

fn ensure_type(value: &Value, expected: &str) -> Result<(), String> {
    let matches = match expected.to_ascii_lowercase().as_str() {
        "any" | "object" => true,
        "int" | "integer" | "i64" => matches!(value, Value::Integer(_)),
        "float" | "f64" => matches!(value, Value::Float(_) | Value::Integer(_)),
        "number" => matches!(value, Value::Float(_) | Value::Integer(_)),
        "bool" | "boolean" => matches!(value, Value::Bool(_)),
        "string" | "str" => matches!(value, Value::String(_)),
        "array" | "list" => matches!(value, Value::Array(_)),
        "tuple" => matches!(value, Value::Tuple(_)),
        "set" => matches!(value, Value::Set(_)),
        "map" | "dict" => matches!(value, Value::Map(_)),
        "null" | "none" => matches!(value, Value::Null),
        expected => match value {
            Value::Struct(instance) => instance.borrow().name == expected,
            Value::EnumType(name, _) | Value::EnumMember(name, _) => name == expected,
            _ => false,
        },
    };
    if matches {
        Ok(())
    } else {
        Err(format!(
            "expected type '{expected}', received '{}'",
            value.type_name()
        ))
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Integer(value) => *value != 0,
        Value::Float(value) => *value != 0.0,
        Value::String(value) => !value.is_empty(),
        Value::Array(value) | Value::Set(value) => !value.borrow().is_empty(),
        Value::Tuple(value) => !value.is_empty(),
        Value::Map(value) => !value.borrow().is_empty(),
        _ => true,
    }
}

fn binary(operator: &str, left: Value, right: Value) -> Result<Value, String> {
    match operator {
        "==" => Ok(Value::Bool(left == right)),
        "!=" => Ok(Value::Bool(left != right)),
        "and" => Ok(if truthy(&left) { right } else { left }),
        "or" => Ok(if truthy(&left) { left } else { right }),
        "in" => contains(&right, &left).map(Value::Bool),
        "+" => match (left, right) {
            (Value::Integer(a), Value::Integer(b)) => checked_int(a.checked_add(b), "addition"),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a + b)),
            (Value::Integer(a), Value::Float(b)) => Ok(Value::Float(a as f64 + b)),
            (Value::Float(a), Value::Integer(b)) => Ok(Value::Float(a + b as f64)),
            (Value::String(a), Value::String(b)) => Ok(Value::String(a + &b)),
            (Value::Array(a), Value::Array(b)) => Ok(Value::Array(Rc::new(RefCell::new(
                [a.borrow().clone(), b.borrow().clone()].concat(),
            )))),
            (a, b) => type_error("+", &a, &b),
        },
        "-" | "*" | "/" | "%" | "**" | "&" | "|" | "^" | "<<" | ">>" => {
            numeric_binary(operator, left, right)
        }
        "<" | "<=" | ">" | ">=" => compare(operator, left, right),
        _ => Err(format!("unsupported operator '{operator}'")),
    }
}

fn numeric_binary(operator: &str, left: Value, right: Value) -> Result<Value, String> {
    if let (Value::Integer(a), Value::Integer(b)) = (&left, &right) {
        let result = match operator {
            "-" => a.checked_sub(*b).map(Value::Integer),
            "*" => a.checked_mul(*b).map(Value::Integer),
            "/" if *b != 0 => {
                return Ok(Value::Float(*a as f64 / *b as f64));
            }
            "/" if *b == 0 => return Err("division by zero".to_owned()),
            "%" if *b != 0 => a.checked_rem(*b).map(Value::Integer),
            "%" => return Err("division by zero".to_owned()),
            "**" if (0..=u32::MAX as i64).contains(b) => {
                a.checked_pow(*b as u32).map(Value::Integer)
            }
            "**" if *b < 0 => {
                let value = (*a as f64).powf(*b as f64);
                if value.is_finite() {
                    return Ok(Value::Float(value));
                }
                return Err("integer exponentiation produced a non-finite result".to_owned());
            }
            "&" => Some(Value::Integer(*a & *b)),
            "|" => Some(Value::Integer(*a | *b)),
            "^" => Some(Value::Integer(*a ^ *b)),
            "<<" if (0..64).contains(b) => a.checked_shl(*b as u32).map(Value::Integer),
            ">>" if (0..64).contains(b) => a.checked_shr(*b as u32).map(Value::Integer),
            _ => None,
        };
        return result.ok_or_else(|| format!("integer {operator} overflow or invalid operand"));
    }
    let (a, b) = (as_number(&left), as_number(&right));
    match (a, b) {
        (Some(a), Some(b)) => match operator {
            "-" => Ok(Value::Float(a - b)),
            "*" => Ok(Value::Float(a * b)),
            "/" if b != 0.0 => Ok(Value::Float(a / b)),
            "/" => Err("division by zero".to_owned()),
            "%" if b != 0.0 => Ok(Value::Float(a % b)),
            "%" => Err("division by zero".to_owned()),
            "**" => Ok(Value::Float(a.powf(b))),
            _ => type_error(operator, &left, &right),
        },
        _ => type_error(operator, &left, &right),
    }
}

fn checked_int(result: Option<i64>, operation: &str) -> Result<Value, String> {
    result
        .map(Value::Integer)
        .ok_or_else(|| format!("integer {operation} overflow"))
}

fn as_number(value: &Value) -> Option<f64> {
    match value {
        Value::Integer(value) => Some(*value as f64),
        Value::Float(value) => Some(*value),
        _ => None,
    }
}

fn compare(operator: &str, left: Value, right: Value) -> Result<Value, String> {
    let ordering = match (&left, &right) {
        (Value::Integer(a), Value::Integer(b)) => Some(a.cmp(b)),
        (Value::Float(a), Value::Float(b)) => a.partial_cmp(b),
        (Value::Integer(a), Value::Float(b)) => (*a as f64).partial_cmp(b),
        (Value::Float(a), Value::Integer(b)) => a.partial_cmp(&(*b as f64)),
        (Value::String(a), Value::String(b)) => Some(a.cmp(b)),
        _ => return type_error(operator, &left, &right),
    };
    let Some(ordering) = ordering else {
        return Err("cannot compare NaN values".to_owned());
    };
    Ok(Value::Bool(match operator {
        "<" => ordering.is_lt(),
        "<=" => !ordering.is_gt(),
        ">" => ordering.is_gt(),
        ">=" => !ordering.is_lt(),
        _ => unreachable!(),
    }))
}

fn type_error<T>(operator: &str, left: &Value, right: &Value) -> Result<T, String> {
    Err(format!(
        "operator '{operator}' is not defined for {} and {}",
        left.type_name(),
        right.type_name()
    ))
}

fn contains(collection: &Value, value: &Value) -> Result<bool, String> {
    match collection {
        Value::Array(values) | Value::Set(values) => Ok(values.borrow().contains(value)),
        Value::Tuple(values) => Ok(values.contains(value)),
        Value::String(string) => match value {
            Value::String(value) => Ok(string.contains(value)),
            _ => Err("string membership requires a string value".to_owned()),
        },
        Value::Map(map) => match value {
            Value::String(key) => Ok(map.borrow().contains_key(key)),
            _ => Err("map membership requires a string key".to_owned()),
        },
        _ => Err(format!(
            "membership is not supported for {}",
            collection.type_name()
        )),
    }
}

fn iterable_values(value: Value) -> Result<Vec<Value>, String> {
    match value {
        Value::Array(values) | Value::Set(values) => Ok(values.borrow().clone()),
        Value::Tuple(values) => Ok(values),
        Value::String(value) => Ok(value
            .chars()
            .map(|character| Value::String(character.to_string()))
            .collect()),
        Value::Map(values) => Ok(values.borrow().keys().cloned().map(Value::String).collect()),
        _ => Err(format!("{} is not iterable", value.type_name())),
    }
}

fn index_value(object: Value, index: Value) -> Result<Value, String> {
    match (object, index) {
        (Value::Array(values), Value::Integer(index)) => {
            let values = values.borrow();
            let index = normalized_index(index, values.len())
                .ok_or_else(|| "sequence index is out of bounds".to_owned())?;
            Ok(values[index].clone())
        }
        (Value::Tuple(values), Value::Integer(index)) => {
            let index = normalized_index(index, values.len())
                .ok_or_else(|| "sequence index is out of bounds".to_owned())?;
            Ok(values[index].clone())
        }
        (Value::String(value), Value::Integer(index)) => {
            let chars = value.chars().collect::<Vec<_>>();
            let index = normalized_index(index, chars.len())
                .ok_or_else(|| "string index is out of bounds".to_owned())?;
            Ok(Value::String(chars[index].to_string()))
        }
        (Value::Map(values), Value::String(key)) => values
            .borrow()
            .get(&key)
            .cloned()
            .ok_or_else(|| format!("map has no key '{key}'")),
        (Value::Map(_), _) => Err("map index must be a string".to_owned()),
        (object, _) => Err(format!("{} does not support indexing", object.type_name())),
    }
}

fn normalized_index(index: i64, length: usize) -> Option<usize> {
    let length = i64::try_from(length).ok()?;
    let index = if index < 0 {
        length.checked_add(index)?
    } else {
        index
    };
    usize::try_from(index)
        .ok()
        .filter(|index| *index < length as usize)
}

fn range(arguments: Vec<Value>) -> Result<Value, String> {
    let values = arguments
        .iter()
        .map(|value| match value {
            Value::Integer(value) => Ok(*value),
            _ => Err("range arguments must be integers".to_owned()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (start, end, step) = match values.as_slice() {
        [end] => (0, *end, 1),
        [start, end] => (*start, *end, 1),
        [start, end, step] if *step != 0 => (*start, *end, *step),
        [_, _, _] => return Err("range step cannot be zero".to_owned()),
        _ => return Err("range expects one to three integer arguments".to_owned()),
    };
    let mut result = Vec::new();
    let mut current = start;
    while if step > 0 {
        current < end
    } else {
        current > end
    } {
        if result.len() >= MAX_LOOP_ITERATIONS {
            return Err("range exceeds the 100000 item safety limit".to_owned());
        }
        result.push(Value::Integer(current));
        current = current
            .checked_add(step)
            .ok_or_else(|| "range step overflow".to_owned())?;
    }
    Ok(Value::Array(Rc::new(RefCell::new(result))))
}

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn runs_functions_loops_collections_and_output() {
        let source = r#"
            fn square(value: int) -> int {
                return value * value;
            }
            var total: int = 0;
            for value in range(1, 5) {
                total += square(value);
            }
            let evens = [value for value in range(0, 6) if value % 2 == 0];
            print(total, evens, "ok".upper());
        "#;
        let result = run(source).unwrap();
        assert_eq!(result.output, "30 [0, 2, 4] OK\n");
    }

    #[test]
    fn supports_structs_enums_and_catching_errors() {
        let source = r#"
            enum Color { Red, Green, Blue }
            struct Point {
                x: int;
                y: int;
                fn sum() -> int { return this.x + self.y; }
            }
            let point = Point(2, 3);
            try {
                let broken = 1 / 0;
            } catch (error) {
                print(Color.Green, point.sum(), error);
            }
        "#;
        let result = run(source).unwrap();
        assert!(result.output.starts_with("Color.Green 5 "));
    }

    #[test]
    fn checks_mutability_and_short_circuits_boolean_operators() {
        assert!(run("let value = 1; value = 2;").is_err());
        let result = run("print(false and missing, true or missing);").unwrap();
        assert_eq!(result.output, "false true\n");
    }

    #[test]
    fn supports_negative_indexes_and_mutable_arrays() {
        let result =
            run("var items = [1, 2]; items[-1] = 3; items.push(4); print(items);").unwrap();
        assert_eq!(result.output, "[1, 3, 4]\n");
    }

    #[test]
    fn supports_negative_integer_exponents_and_order_independent_sets() {
        let result = run("print(2 ** -1, set {1, 2} == set {2, 1});").unwrap();
        assert_eq!(result.output, "0.5 true\n");
    }

    #[test]
    fn supports_closures_and_string_keyed_maps() {
        let source = r#"
            fn make_adder(amount: int) {
                return fn(value: int) {
                    return value + amount;
                };
            }
            let add_three = make_adder(3);
            let data = map { answer: add_three(39), "label": "ok" };
            print(data["answer"], data["label"], "answer" in data);
        "#;
        assert_eq!(run(source).unwrap().output, "42 ok true\n");
    }

    #[test]
    fn exposes_printed_output() {
        let result = run("print(type(4));").unwrap();
        assert_eq!(result.output, "int\n");
    }

    #[test]
    fn follows_python_like_unary_power_and_boolean_precedence() {
        let result = run("print(-2 ** 2, not 1 == 2, true and 7, false or 9);").unwrap();
        assert_eq!(result.output, "-4 true 7 9\n");
    }

    #[test]
    fn limits_recursion_without_blocking_normal_recursive_functions() {
        let source = r#"
            fn factorial(n: int) -> int {
                if n <= 1 { return 1; }
                return n * factorial(n - 1);
            }
            print(factorial(5));
        "#;
        assert_eq!(run(source).unwrap().output, "120\n");
        assert!(
            run("fn recurse() { recurse(); } recurse();")
                .unwrap_err()
                .contains("64-level safety limit")
        );
    }
}
