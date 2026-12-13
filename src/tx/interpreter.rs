use super::{
    ast::{Expr, FunctionDecl, Literal, Program, Stmt, StructDecl},
    lexer::lex,
    parser::parse,
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet},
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
    SetMethod(SetMethod, Rc<RefCell<Vec<Value>>>),
    MapMethod(MapMethod, Rc<RefCell<BTreeMap<String, Value>>>),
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

#[derive(Clone, Copy, PartialEq, Eq)]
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
    AssertEq,
    AssertNe,
    AssertApprox,
    Abs,
    Min,
    Max,
    Sum,
    Round,
    Floor,
    Ceil,
    Sqrt,
    Pow,
    Clamp,
    First,
    Last,
    Reverse,
    Sort,
    Unique,
    Enumerate,
    Zip,
    All,
    Any,
    Filter,
    Transform,
    Reduce,
    Join,
    Split,
    Replace,
    Trim,
    StartsWith,
    EndsWith,
    Contains,
    Keys,
    Values,
    Items,
    IsEmpty,
    Chars,
    Ord,
    Chr,
    JsonEncode,
    JsonDecode,
    ToArray,
    ToTuple,
    ToSet,
    ToMap,
    Flatten,
    Take,
    Drop,
    Chunk,
    Find,
    FindIndex,
    Count,
    Partition,
    Repeat,
    IsNumber,
    IsString,
    IsArray,
    IsMap,
    IsSet,
    IsTuple,
    Repr,
    Merge,
    Copy,
    IsFinite,
    IsNan,
    RangeInclusive,
}

#[derive(Clone, Copy)]
enum ArrayMethod {
    Push,
    Pop,
    Clear,
    Extend,
    Insert,
    Remove,
    Contains,
    Reverse,
    Sort,
    Unique,
    Slice,
    Count,
    Take,
}

#[derive(Clone, Copy)]
enum SetMethod {
    Add,
    Remove,
    Contains,
    Union,
    Intersection,
    Difference,
    SymmetricDifference,
}

#[derive(Clone, Copy)]
enum MapMethod {
    Keys,
    Values,
    Items,
    Has,
    Get,
    Remove,
    Clear,
    Set,
    SetDefault,
    Merge,
}

#[derive(Clone, Copy)]
enum StringMethod {
    Upper,
    Lower,
    Trim,
    Contains,
    StartsWith,
    EndsWith,
    Replace,
    Split,
    Chars,
    Count,
    Repeat,
    IsDigit,
    IsAlpha,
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

fn integer_float_equal(integer: i64, float: f64) -> bool {
    float.is_finite()
        && float.fract() == 0.0
        && float >= i64::MIN as f64
        && float < -(i64::MIN as f64)
        && float as i64 == integer
}

fn integer_float_order(integer: i64, float: f64) -> Result<std::cmp::Ordering, String> {
    if float.is_nan() {
        return Err("cannot order NaN values".to_owned());
    }
    if float < i64::MIN as f64 {
        return Ok(std::cmp::Ordering::Greater);
    }
    if float >= -(i64::MIN as f64) {
        return Ok(std::cmp::Ordering::Less);
    }
    let truncated = float as i64;
    Ok(match integer.cmp(&truncated) {
        std::cmp::Ordering::Equal if float > 0.0 => std::cmp::Ordering::Less,
        std::cmp::Ordering::Equal => std::cmp::Ordering::Greater,
        ordering => ordering,
    })
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Integer(a), Self::Integer(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a == b,
            (Self::Integer(a), Self::Float(b)) => integer_float_equal(*a, *b),
            (Self::Float(a), Self::Integer(b)) => integer_float_equal(*b, *a),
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
            Self::ArrayMethod(_, _)
            | Self::SetMethod(_, _)
            | Self::MapMethod(_, _)
            | Self::StringMethod(_, _) => {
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
        let builtins = Environment::new(None);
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
            ("assert_eq", Builtin::AssertEq),
            ("assert_ne", Builtin::AssertNe),
            ("assert_approx", Builtin::AssertApprox),
            ("abs", Builtin::Abs),
            ("min", Builtin::Min),
            ("max", Builtin::Max),
            ("sum", Builtin::Sum),
            ("round", Builtin::Round),
            ("floor", Builtin::Floor),
            ("ceil", Builtin::Ceil),
            ("sqrt", Builtin::Sqrt),
            ("pow", Builtin::Pow),
            ("clamp", Builtin::Clamp),
            ("first", Builtin::First),
            ("last", Builtin::Last),
            ("reverse", Builtin::Reverse),
            ("sort", Builtin::Sort),
            ("unique", Builtin::Unique),
            ("enumerate", Builtin::Enumerate),
            ("zip", Builtin::Zip),
            ("all", Builtin::All),
            ("any", Builtin::Any),
            ("filter", Builtin::Filter),
            ("transform", Builtin::Transform),
            ("reduce", Builtin::Reduce),
            ("join", Builtin::Join),
            ("split", Builtin::Split),
            ("replace", Builtin::Replace),
            ("trim", Builtin::Trim),
            ("starts_with", Builtin::StartsWith),
            ("ends_with", Builtin::EndsWith),
            ("contains", Builtin::Contains),
            ("keys", Builtin::Keys),
            ("values", Builtin::Values),
            ("items", Builtin::Items),
            ("is_empty", Builtin::IsEmpty),
            ("chars", Builtin::Chars),
            ("ord", Builtin::Ord),
            ("chr", Builtin::Chr),
            ("json_encode", Builtin::JsonEncode),
            ("json_decode", Builtin::JsonDecode),
            ("to_array", Builtin::ToArray),
            ("to_tuple", Builtin::ToTuple),
            ("to_set", Builtin::ToSet),
            ("to_map", Builtin::ToMap),
            ("flatten", Builtin::Flatten),
            ("take", Builtin::Take),
            ("drop", Builtin::Drop),
            ("chunk", Builtin::Chunk),
            ("find", Builtin::Find),
            ("find_index", Builtin::FindIndex),
            ("count", Builtin::Count),
            ("partition", Builtin::Partition),
            ("repeat", Builtin::Repeat),
            ("is_number", Builtin::IsNumber),
            ("is_string", Builtin::IsString),
            ("is_array", Builtin::IsArray),
            ("is_map", Builtin::IsMap),
            ("is_set", Builtin::IsSet),
            ("is_tuple", Builtin::IsTuple),
            ("repr", Builtin::Repr),
            ("merge", Builtin::Merge),
            ("copy", Builtin::Copy),
            ("is_finite", Builtin::IsFinite),
            ("is_nan", Builtin::IsNan),
            ("range_inclusive", Builtin::RangeInclusive),
        ] {
            builtins
                .borrow_mut()
                .define(name, Value::Builtin(builtin), false)
                .expect("fresh global environment accepts built-ins");
        }
        let globals = Environment::new(Some(builtins));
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
            Expr::Array(values) => {
                if values.len() > MAX_LOOP_ITERATIONS {
                    return Err("array exceeds the 100000 item safety limit".to_owned());
                }
                Ok(Value::Array(Rc::new(RefCell::new(
                    values
                        .iter()
                        .map(|value| self.evaluate(value, environment.clone()))
                        .collect::<Result<Vec<_>, _>>()?,
                ))))
            }
            Expr::Tuple(values) => {
                if values.len() > MAX_LOOP_ITERATIONS {
                    return Err("tuple exceeds the 100000 item safety limit".to_owned());
                }
                Ok(Value::Tuple(
                    values
                        .iter()
                        .map(|value| self.evaluate(value, environment.clone()))
                        .collect::<Result<Vec<_>, _>>()?,
                ))
            }
            Expr::Set(values) => {
                if values.len() > MAX_LOOP_ITERATIONS {
                    return Err("set exceeds the 100000 item safety limit".to_owned());
                }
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
                if entries.len() > MAX_LOOP_ITERATIONS {
                    return Err("map exceeds the 100000 item safety limit".to_owned());
                }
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
                "is_empty" => Ok(Value::Bool(array.borrow().is_empty())),
                "push" => Ok(Value::ArrayMethod(ArrayMethod::Push, array)),
                "pop" => Ok(Value::ArrayMethod(ArrayMethod::Pop, array)),
                "clear" => Ok(Value::ArrayMethod(ArrayMethod::Clear, array)),
                "extend" => Ok(Value::ArrayMethod(ArrayMethod::Extend, array)),
                "insert" => Ok(Value::ArrayMethod(ArrayMethod::Insert, array)),
                "remove" => Ok(Value::ArrayMethod(ArrayMethod::Remove, array)),
                "contains" => Ok(Value::ArrayMethod(ArrayMethod::Contains, array)),
                "reverse" => Ok(Value::ArrayMethod(ArrayMethod::Reverse, array)),
                "sort" => Ok(Value::ArrayMethod(ArrayMethod::Sort, array)),
                "unique" => Ok(Value::ArrayMethod(ArrayMethod::Unique, array)),
                "slice" => Ok(Value::ArrayMethod(ArrayMethod::Slice, array)),
                "count" => Ok(Value::ArrayMethod(ArrayMethod::Count, array)),
                "take" => Ok(Value::ArrayMethod(ArrayMethod::Take, array)),
                _ => Err(format!("array has no member '{name}'")),
            },
            Value::String(string) => match name {
                "length" | "len" => Ok(Value::Integer(string.chars().count() as i64)),
                "is_empty" => Ok(Value::Bool(string.is_empty())),
                "upper" => Ok(Value::StringMethod(StringMethod::Upper, string)),
                "lower" => Ok(Value::StringMethod(StringMethod::Lower, string)),
                "trim" => Ok(Value::StringMethod(StringMethod::Trim, string)),
                "contains" => Ok(Value::StringMethod(StringMethod::Contains, string)),
                "starts_with" => Ok(Value::StringMethod(StringMethod::StartsWith, string)),
                "ends_with" => Ok(Value::StringMethod(StringMethod::EndsWith, string)),
                "replace" => Ok(Value::StringMethod(StringMethod::Replace, string)),
                "split" => Ok(Value::StringMethod(StringMethod::Split, string)),
                "chars" => Ok(Value::StringMethod(StringMethod::Chars, string)),
                "count" => Ok(Value::StringMethod(StringMethod::Count, string)),
                "repeat" => Ok(Value::StringMethod(StringMethod::Repeat, string)),
                "is_digit" => Ok(Value::StringMethod(StringMethod::IsDigit, string)),
                "is_alpha" => Ok(Value::StringMethod(StringMethod::IsAlpha, string)),
                _ => Err(format!("string has no member '{name}'")),
            },
            Value::Tuple(values) if name == "length" || name == "len" => {
                Ok(Value::Integer(values.len() as i64))
            }
            Value::Map(map) => match name {
                "length" | "len" => Ok(Value::Integer(map.borrow().len() as i64)),
                "is_empty" => Ok(Value::Bool(map.borrow().is_empty())),
                "keys" => Ok(Value::MapMethod(MapMethod::Keys, map)),
                "values" => Ok(Value::MapMethod(MapMethod::Values, map)),
                "items" => Ok(Value::MapMethod(MapMethod::Items, map)),
                "has" => Ok(Value::MapMethod(MapMethod::Has, map)),
                "get" => Ok(Value::MapMethod(MapMethod::Get, map)),
                "remove" => Ok(Value::MapMethod(MapMethod::Remove, map)),
                "clear" => Ok(Value::MapMethod(MapMethod::Clear, map)),
                "set" => Ok(Value::MapMethod(MapMethod::Set, map)),
                "set_default" => Ok(Value::MapMethod(MapMethod::SetDefault, map)),
                "merge" => Ok(Value::MapMethod(MapMethod::Merge, map)),
                _ => Err(format!("map has no member '{name}'")),
            },
            Value::Set(values) => match name {
                "length" | "len" => Ok(Value::Integer(values.borrow().len() as i64)),
                "is_empty" => Ok(Value::Bool(values.borrow().is_empty())),
                "add" => Ok(Value::SetMethod(SetMethod::Add, values)),
                "remove" => Ok(Value::SetMethod(SetMethod::Remove, values)),
                "contains" => Ok(Value::SetMethod(SetMethod::Contains, values)),
                "union" => Ok(Value::SetMethod(SetMethod::Union, values)),
                "intersection" => Ok(Value::SetMethod(SetMethod::Intersection, values)),
                "difference" => Ok(Value::SetMethod(SetMethod::Difference, values)),
                "symmetric_difference" => {
                    Ok(Value::SetMethod(SetMethod::SymmetricDifference, values))
                }
                _ => Err(format!("set has no member '{name}'")),
            },
            value => Err(format!("{} has no member '{name}'", value.type_name())),
        }
    }

    fn call(&mut self, callee: Value, arguments: Vec<Value>) -> Result<Value, String> {
        match callee {
            Value::Builtin(builtin) => self.call_builtin(builtin, arguments),
            Value::ArrayMethod(method, array) => call_array_method(method, array, arguments),
            Value::SetMethod(method, set) => call_set_method(method, set, arguments),
            Value::MapMethod(method, map) => call_map_method(method, map, arguments),
            Value::StringMethod(method, string) => call_string_method(method, string, arguments),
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
            Builtin::Range => range(arguments, false),
            Builtin::RangeInclusive => range(arguments, true),
            Builtin::Assert => match arguments.as_slice() {
                [Value::Bool(true)] => Ok(Value::Null),
                [Value::Bool(false)] => Err("assertion failed".to_owned()),
                [Value::Bool(true), _] => Ok(Value::Null),
                [Value::Bool(false), message] => Err(format!("assertion failed: {message}")),
                [_, _] => Err("assert expects a boolean condition".to_owned()),
                [_] => Err("assert expects a boolean condition".to_owned()),
                _ => Err("assert expects one or two arguments".to_owned()),
            },
            Builtin::AssertEq => assert_equal(arguments, true),
            Builtin::AssertNe => assert_equal(arguments, false),
            Builtin::AssertApprox => assert_approx(arguments),
            Builtin::Abs => match arguments.as_slice() {
                [Value::Integer(value)] => value
                    .checked_abs()
                    .map(Value::Integer)
                    .ok_or_else(|| "abs overflow for minimum signed integer".to_owned()),
                [Value::Float(value)] => Ok(Value::Float(value.abs())),
                [_] => Err("abs expects a number".to_owned()),
                _ => Err("abs expects exactly one argument".to_owned()),
            },
            Builtin::Min => extreme(arguments, false),
            Builtin::Max => extreme(arguments, true),
            Builtin::Sum => sum_values(arguments),
            Builtin::Round => round_value(arguments),
            Builtin::Floor => integral_float(arguments, false),
            Builtin::Ceil => integral_float(arguments, true),
            Builtin::Sqrt => match arguments.as_slice() {
                [value] => {
                    let value = as_number(value).ok_or("sqrt expects a number")?;
                    if value < 0.0 {
                        Err("sqrt is undefined for negative numbers".to_owned())
                    } else {
                        Ok(Value::Float(value.sqrt()))
                    }
                }
                _ => Err("sqrt expects exactly one argument".to_owned()),
            },
            Builtin::Pow => match arguments.as_slice() {
                [base, exponent] => numeric_binary("**", base.clone(), exponent.clone()),
                _ => Err("pow expects exactly two arguments".to_owned()),
            },
            Builtin::Clamp => clamp_value(arguments),
            Builtin::First => first_or_last(arguments, false),
            Builtin::Last => first_or_last(arguments, true),
            Builtin::Reverse => transform_iterable(arguments, |mut values| {
                values.reverse();
                Ok(values)
            }),
            Builtin::Sort => transform_iterable(arguments, sort_values),
            Builtin::Unique => transform_iterable(arguments, |values| Ok(unique_values(values))),
            Builtin::Enumerate => enumerate_values(arguments),
            Builtin::Zip => zip_values(arguments),
            Builtin::All | Builtin::Any => all_or_any(builtin, arguments),
            Builtin::Filter | Builtin::Transform => self.filter_or_transform(builtin, arguments),
            Builtin::Reduce => self.reduce_values(arguments),
            Builtin::Join => join_values(arguments),
            Builtin::Split => split_value(arguments),
            Builtin::Replace => replace_value(arguments),
            Builtin::Trim => match arguments.as_slice() {
                [Value::String(value)] => Ok(Value::String(value.trim().to_owned())),
                [_] => Err("trim expects a string".to_owned()),
                _ => Err("trim expects exactly one argument".to_owned()),
            },
            Builtin::StartsWith | Builtin::EndsWith => starts_or_ends_with(builtin, arguments),
            Builtin::Contains => match arguments.as_slice() {
                [collection, value] => contains(collection, value).map(Value::Bool),
                _ => Err("contains expects a collection and a value".to_owned()),
            },
            Builtin::Keys | Builtin::Values | Builtin::Items => map_entries(builtin, arguments),
            Builtin::IsEmpty => match arguments.as_slice() {
                [value] => Ok(Value::Bool(is_empty(value)?)),
                _ => Err("is_empty expects exactly one argument".to_owned()),
            },
            Builtin::Chars => match arguments.as_slice() {
                [Value::String(value)] => Ok(Value::Array(Rc::new(RefCell::new(
                    value
                        .chars()
                        .map(|character| Value::String(character.to_string()))
                        .collect(),
                )))),
                [_] => Err("chars expects a string".to_owned()),
                _ => Err("chars expects exactly one argument".to_owned()),
            },
            Builtin::Ord => match arguments.as_slice() {
                [Value::String(value)] => {
                    let mut characters = value.chars();
                    match (characters.next(), characters.next()) {
                        (Some(character), None) => {
                            Ok(Value::Integer(i64::from(u32::from(character))))
                        }
                        _ => {
                            Err("ord expects a string containing exactly one character".to_owned())
                        }
                    }
                }
                [_] => Err("ord expects a string".to_owned()),
                _ => Err("ord expects exactly one argument".to_owned()),
            },
            Builtin::Chr => match arguments.as_slice() {
                [Value::Integer(value)] => u32::try_from(*value)
                    .ok()
                    .and_then(char::from_u32)
                    .map(|character| Value::String(character.to_string()))
                    .ok_or_else(|| "chr argument is not a valid Unicode scalar value".to_owned()),
                [_] => Err("chr expects an integer Unicode code point".to_owned()),
                _ => Err("chr expects exactly one argument".to_owned()),
            },
            Builtin::JsonEncode => match arguments.as_slice() {
                [value] => json_encode(value).map(Value::String),
                _ => Err("json_encode expects exactly one argument".to_owned()),
            },
            Builtin::JsonDecode => match arguments.as_slice() {
                [Value::String(value)] => serde_json::from_str(value)
                    .map_err(|error| format!("invalid JSON: {error}"))
                    .and_then(json_to_value),
                [_] => Err("json_decode expects a string".to_owned()),
                _ => Err("json_decode expects exactly one argument".to_owned()),
            },
            Builtin::ToArray => convert_iterable(arguments, ContainerKind::Array),
            Builtin::ToTuple => convert_iterable(arguments, ContainerKind::Tuple),
            Builtin::ToSet => convert_iterable(arguments, ContainerKind::Set),
            Builtin::ToMap => convert_to_map(arguments),
            Builtin::Flatten => flatten_values(arguments),
            Builtin::Take => take_or_drop(arguments, true),
            Builtin::Drop => take_or_drop(arguments, false),
            Builtin::Chunk => chunk_values(arguments),
            Builtin::Find | Builtin::FindIndex => self.find_value(builtin, arguments),
            Builtin::Count => count_values(arguments),
            Builtin::Partition => self.partition_values(arguments),
            Builtin::Repeat => repeat_value(arguments),
            Builtin::IsNumber => type_predicate(arguments, |value| as_number(value).is_some()),
            Builtin::IsString => {
                type_predicate(arguments, |value| matches!(value, Value::String(_)))
            }
            Builtin::IsArray => type_predicate(arguments, |value| matches!(value, Value::Array(_))),
            Builtin::IsMap => type_predicate(arguments, |value| matches!(value, Value::Map(_))),
            Builtin::IsSet => type_predicate(arguments, |value| matches!(value, Value::Set(_))),
            Builtin::IsTuple => type_predicate(arguments, |value| matches!(value, Value::Tuple(_))),
            Builtin::Repr => match arguments.as_slice() {
                [Value::String(value)] => Ok(Value::String(format!("{value:?}"))),
                [value] => Ok(Value::String(value.to_string())),
                _ => Err("repr expects exactly one argument".to_owned()),
            },
            Builtin::Merge => merge_maps(arguments),
            Builtin::Copy => copy_value(arguments),
            Builtin::IsFinite | Builtin::IsNan => match arguments.as_slice() {
                [Value::Float(value)] => Ok(Value::Bool(if builtin == Builtin::IsFinite {
                    value.is_finite()
                } else {
                    value.is_nan()
                })),
                [Value::Integer(_)] => Ok(Value::Bool(builtin == Builtin::IsFinite)),
                [_] => Err("is_finite/is_nan expects a number".to_owned()),
                _ => Err("is_finite/is_nan expects exactly one number".to_owned()),
            },
        }
    }

    fn filter_or_transform(
        &mut self,
        builtin: Builtin,
        arguments: Vec<Value>,
    ) -> Result<Value, String> {
        let [function, iterable] = arguments.as_slice() else {
            let name = if builtin == Builtin::Filter {
                "filter"
            } else {
                "transform"
            };
            return Err(format!("{name} expects a function and an iterable"));
        };
        let values = iterable_values(iterable.clone())?;
        if values.len() > MAX_LOOP_ITERATIONS {
            return Err("collection exceeds the 100000 item safety limit".to_owned());
        }
        let mut result = Vec::new();
        for value in values {
            let transformed = self.call(function.clone(), vec![value.clone()])?;
            if builtin == Builtin::Filter {
                if truthy(&transformed) {
                    result.push(value);
                }
            } else {
                result.push(transformed);
            }
        }
        Ok(Value::Array(Rc::new(RefCell::new(result))))
    }

    fn reduce_values(&mut self, arguments: Vec<Value>) -> Result<Value, String> {
        let [function, iterable, initial] = arguments.as_slice() else {
            return Err("reduce expects a function, iterable, and initial value".to_owned());
        };
        let values = iterable_values(iterable.clone())?;
        if values.len() > MAX_LOOP_ITERATIONS {
            return Err("collection exceeds the 100000 item safety limit".to_owned());
        }
        let mut accumulator = initial.clone();
        for value in values {
            accumulator = self.call(function.clone(), vec![accumulator, value])?;
        }
        Ok(accumulator)
    }

    fn find_value(&mut self, builtin: Builtin, arguments: Vec<Value>) -> Result<Value, String> {
        let [function, iterable] = arguments.as_slice() else {
            return Err("find/find_index expect a predicate and an iterable".to_owned());
        };
        let values = iterable_values(iterable.clone())?;
        if values.len() > MAX_LOOP_ITERATIONS {
            return Err("find exceeds the 100000 item safety limit".to_owned());
        }
        for (index, value) in values.into_iter().enumerate() {
            let result = self.call(function.clone(), vec![value.clone()])?;
            if truthy(&result) {
                return Ok(if builtin == Builtin::Find {
                    value
                } else {
                    Value::Integer(index as i64)
                });
            }
        }
        Ok(if builtin == Builtin::Find {
            Value::Null
        } else {
            Value::Integer(-1)
        })
    }

    fn partition_values(&mut self, arguments: Vec<Value>) -> Result<Value, String> {
        let [function, iterable] = arguments.as_slice() else {
            return Err("partition expects a predicate and an iterable".to_owned());
        };
        let values = iterable_values(iterable.clone())?;
        if values.len() > MAX_LOOP_ITERATIONS {
            return Err("partition exceeds the 100000 item safety limit".to_owned());
        }
        let mut matches = Vec::new();
        let mut others = Vec::new();
        for value in values {
            let result = self.call(function.clone(), vec![value.clone()])?;
            if truthy(&result) {
                matches.push(value);
            } else {
                others.push(value);
            }
        }
        Ok(Value::Tuple(vec![
            Value::Array(Rc::new(RefCell::new(matches))),
            Value::Array(Rc::new(RefCell::new(others))),
        ]))
    }
}

fn call_array_method(
    method: ArrayMethod,
    array: Rc<RefCell<Vec<Value>>>,
    arguments: Vec<Value>,
) -> Result<Value, String> {
    match (method, arguments.as_slice()) {
        (ArrayMethod::Push, [value]) => {
            let mut array = array.borrow_mut();
            if array.len() >= MAX_LOOP_ITERATIONS {
                return Err("array exceeds the 100000 item safety limit".to_owned());
            }
            array.push(value.clone());
            Ok(Value::Null)
        }
        (ArrayMethod::Pop, []) => Ok(array.borrow_mut().pop().unwrap_or(Value::Null)),
        (ArrayMethod::Clear, []) => {
            array.borrow_mut().clear();
            Ok(Value::Null)
        }
        (ArrayMethod::Extend, [iterable]) => {
            let values = iterable_values(iterable.clone())?;
            let mut array = array.borrow_mut();
            if array.len().saturating_add(values.len()) > MAX_LOOP_ITERATIONS {
                return Err("array exceeds the 100000 item safety limit".to_owned());
            }
            array.extend(values);
            Ok(Value::Null)
        }
        (ArrayMethod::Insert, [Value::Integer(index), value]) => {
            let mut array = array.borrow_mut();
            if array.len() >= MAX_LOOP_ITERATIONS {
                return Err("array exceeds the 100000 item safety limit".to_owned());
            }
            let index = insertion_index(*index, array.len());
            array.insert(index, value.clone());
            Ok(Value::Null)
        }
        (ArrayMethod::Remove, [Value::Integer(index)]) => {
            let mut array = array.borrow_mut();
            let index = normalized_index(*index, array.len())
                .ok_or_else(|| "array index is out of bounds".to_owned())?;
            Ok(array.remove(index))
        }
        (ArrayMethod::Contains, [value]) => Ok(Value::Bool(array.borrow().contains(value))),
        (ArrayMethod::Reverse, []) => {
            array.borrow_mut().reverse();
            Ok(Value::Null)
        }
        (ArrayMethod::Sort, []) => {
            let values = sort_values(array.borrow().clone())?;
            *array.borrow_mut() = values;
            Ok(Value::Null)
        }
        (ArrayMethod::Unique, []) => {
            let values = unique_values(array.borrow().clone());
            *array.borrow_mut() = values;
            Ok(Value::Null)
        }
        (ArrayMethod::Slice, [Value::Integer(start), Value::Integer(end)]) => {
            let array = array.borrow();
            let start = slice_index(*start, array.len());
            let end = slice_index(*end, array.len()).max(start);
            Ok(Value::Array(Rc::new(RefCell::new(
                array[start..end].to_vec(),
            ))))
        }
        (ArrayMethod::Count, [value]) => Ok(Value::Integer(
            array.borrow().iter().filter(|item| *item == value).count() as i64,
        )),
        (ArrayMethod::Take, [Value::Integer(count)]) if *count >= 0 => {
            let array = array.borrow();
            let end = (*count as usize).min(array.len());
            Ok(Value::Array(Rc::new(RefCell::new(array[..end].to_vec()))))
        }
        (ArrayMethod::Push, _) => Err("array.push expects one argument".to_owned()),
        (ArrayMethod::Pop, _) => Err("array.pop expects no arguments".to_owned()),
        (ArrayMethod::Clear, _) => Err("array.clear expects no arguments".to_owned()),
        (ArrayMethod::Extend, _) => Err("array.extend expects one iterable".to_owned()),
        (ArrayMethod::Insert, [_, _]) => Err("array.insert expects an integer index".to_owned()),
        (ArrayMethod::Insert, _) => Err("array.insert expects an index and a value".to_owned()),
        (ArrayMethod::Remove, [_]) => Err("array.remove expects an integer index".to_owned()),
        (ArrayMethod::Remove, _) => Err("array.remove expects one index".to_owned()),
        (ArrayMethod::Contains, _) => Err("array.contains expects one value".to_owned()),
        (ArrayMethod::Reverse, _) => Err("array.reverse expects no arguments".to_owned()),
        (ArrayMethod::Sort, _) => Err("array.sort expects no arguments".to_owned()),
        (ArrayMethod::Unique, _) => Err("array.unique expects no arguments".to_owned()),
        (ArrayMethod::Slice, _) => {
            Err("array.slice expects integer start and end indexes".to_owned())
        }
        (ArrayMethod::Count, _) => Err("array.count expects one value".to_owned()),
        (ArrayMethod::Take, [_]) => Err("array.take expects a nonnegative integer".to_owned()),
        (ArrayMethod::Take, _) => Err("array.take expects one count".to_owned()),
    }
}

fn call_set_method(
    method: SetMethod,
    set: Rc<RefCell<Vec<Value>>>,
    arguments: Vec<Value>,
) -> Result<Value, String> {
    match (method, arguments.as_slice()) {
        (SetMethod::Add, [value]) => {
            let mut set = set.borrow_mut();
            if !set.contains(value) {
                if set.len() >= MAX_LOOP_ITERATIONS {
                    return Err("set exceeds the 100000 item safety limit".to_owned());
                }
                set.push(value.clone());
            }
            Ok(Value::Null)
        }
        (SetMethod::Remove, [value]) => {
            let mut set = set.borrow_mut();
            if let Some(index) = set.iter().position(|existing| existing == value) {
                set.remove(index);
                Ok(Value::Bool(true))
            } else {
                Ok(Value::Bool(false))
            }
        }
        (SetMethod::Contains, [value]) => Ok(Value::Bool(set.borrow().contains(value))),
        (
            SetMethod::Union
            | SetMethod::Intersection
            | SetMethod::Difference
            | SetMethod::SymmetricDifference,
            [iterable],
        ) => {
            let left = set.borrow().clone();
            let right = iterable_values(iterable.clone())?;
            let result = match method {
                SetMethod::Union => left.into_iter().chain(right).collect::<Vec<_>>(),
                SetMethod::Intersection => left
                    .into_iter()
                    .filter(|value| right.contains(value))
                    .collect(),
                SetMethod::Difference => left
                    .into_iter()
                    .filter(|value| !right.contains(value))
                    .collect(),
                SetMethod::SymmetricDifference => {
                    let mut symmetric = left
                        .iter()
                        .filter(|value| !right.contains(value))
                        .cloned()
                        .collect::<Vec<_>>();
                    symmetric.extend(right.iter().filter(|value| !left.contains(value)).cloned());
                    symmetric
                }
                _ => unreachable!(),
            };
            let result = unique_values(result);
            if result.len() > MAX_LOOP_ITERATIONS {
                return Err("set exceeds the 100000 item safety limit".to_owned());
            }
            Ok(Value::Set(Rc::new(RefCell::new(result))))
        }
        (SetMethod::Add, _) => Err("set.add expects one value".to_owned()),
        (SetMethod::Remove, _) => Err("set.remove expects one value".to_owned()),
        (SetMethod::Contains, _) => Err("set.contains expects one value".to_owned()),
        (SetMethod::Union, _) => Err("set.union expects one iterable".to_owned()),
        (SetMethod::Intersection, _) => Err("set.intersection expects one iterable".to_owned()),
        (SetMethod::Difference, _) => Err("set.difference expects one iterable".to_owned()),
        (SetMethod::SymmetricDifference, _) => {
            Err("set.symmetric_difference expects one iterable".to_owned())
        }
    }
}

fn call_map_method(
    method: MapMethod,
    map: Rc<RefCell<BTreeMap<String, Value>>>,
    arguments: Vec<Value>,
) -> Result<Value, String> {
    match (method, arguments.as_slice()) {
        (MapMethod::Keys, []) => Ok(Value::Array(Rc::new(RefCell::new(
            map.borrow().keys().cloned().map(Value::String).collect(),
        )))),
        (MapMethod::Values, []) => Ok(Value::Array(Rc::new(RefCell::new(
            map.borrow().values().cloned().collect(),
        )))),
        (MapMethod::Items, []) => Ok(Value::Array(Rc::new(RefCell::new(
            map.borrow()
                .iter()
                .map(|(key, value)| Value::Tuple(vec![Value::String(key.clone()), value.clone()]))
                .collect(),
        )))),
        (MapMethod::Has, [Value::String(key)]) => Ok(Value::Bool(map.borrow().contains_key(key))),
        (MapMethod::Get, [Value::String(key)]) => {
            Ok(map.borrow().get(key).cloned().unwrap_or(Value::Null))
        }
        (MapMethod::Get, [Value::String(key), default]) => Ok(map
            .borrow()
            .get(key)
            .cloned()
            .unwrap_or_else(|| default.clone())),
        (MapMethod::Remove, [Value::String(key)]) => {
            Ok(map.borrow_mut().remove(key).unwrap_or(Value::Null))
        }
        (MapMethod::Clear, []) => {
            map.borrow_mut().clear();
            Ok(Value::Null)
        }
        (MapMethod::Set, [Value::String(key), value]) => {
            let mut map = map.borrow_mut();
            if !map.contains_key(key) && map.len() >= MAX_LOOP_ITERATIONS {
                return Err("map exceeds the 100000 item safety limit".to_owned());
            }
            Ok(map
                .insert(key.clone(), value.clone())
                .unwrap_or(Value::Null))
        }
        (MapMethod::SetDefault, [Value::String(key)]) => {
            let mut map = map.borrow_mut();
            if !map.contains_key(key) && map.len() >= MAX_LOOP_ITERATIONS {
                return Err("map exceeds the 100000 item safety limit".to_owned());
            }
            Ok(map.entry(key.clone()).or_insert(Value::Null).clone())
        }
        (MapMethod::SetDefault, [Value::String(key), default]) => {
            let mut map = map.borrow_mut();
            if !map.contains_key(key) && map.len() >= MAX_LOOP_ITERATIONS {
                return Err("map exceeds the 100000 item safety limit".to_owned());
            }
            Ok(map
                .entry(key.clone())
                .or_insert_with(|| default.clone())
                .clone())
        }
        (MapMethod::Merge, [Value::Map(other)]) => {
            let other = other.borrow().clone();
            let mut merged = map.borrow().clone();
            merged.extend(other);
            if merged.len() > MAX_LOOP_ITERATIONS {
                return Err("map exceeds the 100000 item safety limit".to_owned());
            }
            *map.borrow_mut() = merged;
            Ok(Value::Null)
        }
        (MapMethod::Keys, _) => Err("map.keys expects no arguments".to_owned()),
        (MapMethod::Values, _) => Err("map.values expects no arguments".to_owned()),
        (MapMethod::Items, _) => Err("map.items expects no arguments".to_owned()),
        (MapMethod::Has, _) => Err("map.has expects one string key".to_owned()),
        (MapMethod::Get, _) => Err("map.get expects a string key and optional default".to_owned()),
        (MapMethod::Remove, _) => Err("map.remove expects one string key".to_owned()),
        (MapMethod::Clear, _) => Err("map.clear expects no arguments".to_owned()),
        (MapMethod::Set, _) => Err("map.set expects a string key and a value".to_owned()),
        (MapMethod::SetDefault, _) => {
            Err("map.set_default expects a string key and optional default".to_owned())
        }
        (MapMethod::Merge, _) => Err("map.merge expects one map".to_owned()),
    }
}

fn call_string_method(
    method: StringMethod,
    string: String,
    arguments: Vec<Value>,
) -> Result<Value, String> {
    match (method, arguments.as_slice()) {
        (StringMethod::Upper, []) => Ok(Value::String(string.to_uppercase())),
        (StringMethod::Lower, []) => Ok(Value::String(string.to_lowercase())),
        (StringMethod::Trim, []) => Ok(Value::String(string.trim().to_owned())),
        (StringMethod::Contains, [Value::String(value)]) => Ok(Value::Bool(string.contains(value))),
        (StringMethod::StartsWith, [Value::String(value)]) => {
            Ok(Value::Bool(string.starts_with(value)))
        }
        (StringMethod::EndsWith, [Value::String(value)]) => {
            Ok(Value::Bool(string.ends_with(value)))
        }
        (StringMethod::Replace, [Value::String(from), Value::String(to)]) => {
            Ok(Value::String(string.replace(from, to)))
        }
        (StringMethod::Split, []) => Ok(string_array(
            string.split_whitespace().map(str::to_owned).collect(),
        )),
        (StringMethod::Split, [Value::String(separator)]) if !separator.is_empty() => Ok(
            string_array(string.split(separator).map(str::to_owned).collect()),
        ),
        (StringMethod::Split, [Value::String(_)]) => {
            Err("string.split separator cannot be empty".to_owned())
        }
        (StringMethod::Chars, []) => Ok(string_array(
            string
                .chars()
                .map(|character| character.to_string())
                .collect(),
        )),
        (StringMethod::Count, [Value::String(needle)]) => {
            Ok(Value::Integer(string.matches(needle).count() as i64))
        }
        (StringMethod::Repeat, [Value::Integer(count)]) if *count >= 0 => {
            let count = usize::try_from(*count).unwrap_or(usize::MAX);
            if string.len().saturating_mul(count) > MAX_STRING_BYTES {
                return Err("repeated string exceeds the 1000000 byte safety limit".to_owned());
            }
            Ok(Value::String(string.repeat(count)))
        }
        (StringMethod::IsDigit, []) => Ok(Value::Bool(
            !string.is_empty() && string.chars().all(char::is_numeric),
        )),
        (StringMethod::IsAlpha, []) => Ok(Value::Bool(
            !string.is_empty() && string.chars().all(char::is_alphabetic),
        )),
        (
            StringMethod::Upper
            | StringMethod::Lower
            | StringMethod::Trim
            | StringMethod::Chars
            | StringMethod::IsDigit
            | StringMethod::IsAlpha,
            _,
        ) => Err("string case, trim, and chars methods expect no arguments".to_owned()),
        (StringMethod::Contains, _) => Err("string.contains expects one string".to_owned()),
        (StringMethod::StartsWith, _) => Err("string.starts_with expects one string".to_owned()),
        (StringMethod::EndsWith, _) => Err("string.ends_with expects one string".to_owned()),
        (StringMethod::Replace, _) => Err("string.replace expects two strings".to_owned()),
        (StringMethod::Split, _) => {
            Err("string.split expects zero or one string separator".to_owned())
        }
        (StringMethod::Count, _) => Err("string.count expects one string".to_owned()),
        (StringMethod::Repeat, [_]) => {
            Err("string.repeat expects a nonnegative integer".to_owned())
        }
        (StringMethod::Repeat, _) => Err("string.repeat expects one count".to_owned()),
    }
}

fn string_array(values: Vec<String>) -> Value {
    Value::Array(Rc::new(RefCell::new(
        values.into_iter().map(Value::String).collect(),
    )))
}

enum ContainerKind {
    Array,
    Tuple,
    Set,
}

fn convert_iterable(arguments: Vec<Value>, kind: ContainerKind) -> Result<Value, String> {
    let [iterable] = arguments.as_slice() else {
        return Err("collection conversion expects exactly one iterable".to_owned());
    };
    let values = iterable_values(iterable.clone())?;
    if values.len() > MAX_LOOP_ITERATIONS {
        return Err("converted collection exceeds the 100000 item safety limit".to_owned());
    }
    Ok(match kind {
        ContainerKind::Array => Value::Array(Rc::new(RefCell::new(values))),
        ContainerKind::Tuple => Value::Tuple(values),
        ContainerKind::Set => Value::Set(Rc::new(RefCell::new(unique_values(values)))),
    })
}

fn convert_to_map(arguments: Vec<Value>) -> Result<Value, String> {
    if let [Value::Map(map)] = arguments.as_slice() {
        return Ok(Value::Map(Rc::new(RefCell::new(map.borrow().clone()))));
    }
    let [iterable] = arguments.as_slice() else {
        return Err("to_map expects one map or an iterable of key/value pairs".to_owned());
    };
    let pairs = iterable_values(iterable.clone())?;
    if pairs.len() > MAX_LOOP_ITERATIONS {
        return Err("map conversion exceeds the 100000 item safety limit".to_owned());
    }
    let mut map = BTreeMap::new();
    for pair in pairs {
        let pair = iterable_values(pair)?;
        let [Value::String(key), value] = pair.as_slice() else {
            return Err("to_map items must be pairs with string keys".to_owned());
        };
        map.insert(key.clone(), value.clone());
    }
    Ok(Value::Map(Rc::new(RefCell::new(map))))
}

fn flatten_values(arguments: Vec<Value>) -> Result<Value, String> {
    let [iterable] = arguments.as_slice() else {
        return Err("flatten expects exactly one iterable".to_owned());
    };
    let mut result = Vec::new();
    flatten_into(iterable.clone(), &mut result, 0)?;
    Ok(Value::Array(Rc::new(RefCell::new(result))))
}

fn flatten_into(value: Value, result: &mut Vec<Value>, depth: usize) -> Result<(), String> {
    if depth > 64 {
        return Err("flatten exceeded the 64-level nesting limit".to_owned());
    }
    match value {
        Value::Array(values) => {
            for value in values.borrow().clone() {
                flatten_into(value, result, depth + 1)?;
            }
        }
        Value::Tuple(values) => {
            for value in values {
                flatten_into(value, result, depth + 1)?;
            }
        }
        value => {
            if result.len() >= MAX_LOOP_ITERATIONS {
                return Err("flatten exceeds the 100000 item safety limit".to_owned());
            }
            result.push(value);
        }
    }
    Ok(())
}

fn take_or_drop(arguments: Vec<Value>, take: bool) -> Result<Value, String> {
    let [iterable, Value::Integer(count)] = arguments.as_slice() else {
        return Err("take/drop expect an iterable and nonnegative integer count".to_owned());
    };
    if *count < 0 {
        return Err("take/drop count cannot be negative".to_owned());
    }
    let values = iterable_values(iterable.clone())?;
    if values.len() > MAX_LOOP_ITERATIONS {
        return Err("take/drop exceeds the 100000 item safety limit".to_owned());
    }
    let count = usize::try_from(*count)
        .unwrap_or(usize::MAX)
        .min(values.len());
    Ok(Value::Array(Rc::new(RefCell::new(if take {
        values.into_iter().take(count).collect()
    } else {
        values.into_iter().skip(count).collect()
    }))))
}

fn chunk_values(arguments: Vec<Value>) -> Result<Value, String> {
    let [iterable, Value::Integer(size)] = arguments.as_slice() else {
        return Err("chunk expects an iterable and positive integer size".to_owned());
    };
    if *size <= 0 {
        return Err("chunk size must be positive".to_owned());
    }
    let values = iterable_values(iterable.clone())?;
    if values.len() > MAX_LOOP_ITERATIONS {
        return Err("chunk exceeds the 100000 item safety limit".to_owned());
    }
    let size = usize::try_from(*size).unwrap_or(usize::MAX);
    let chunks = values
        .chunks(size)
        .map(|chunk| Value::Array(Rc::new(RefCell::new(chunk.to_vec()))))
        .collect();
    Ok(Value::Array(Rc::new(RefCell::new(chunks))))
}

fn count_values(arguments: Vec<Value>) -> Result<Value, String> {
    let [iterable, needle] = arguments.as_slice() else {
        return Err("count expects an iterable and a value".to_owned());
    };
    let values = iterable_values(iterable.clone())?;
    if values.len() > MAX_LOOP_ITERATIONS {
        return Err("count exceeds the 100000 item safety limit".to_owned());
    }
    Ok(Value::Integer(
        values.iter().filter(|value| *value == needle).count() as i64,
    ))
}

fn repeat_value(arguments: Vec<Value>) -> Result<Value, String> {
    let [value, Value::Integer(count)] = arguments.as_slice() else {
        return Err("repeat expects a value and nonnegative integer count".to_owned());
    };
    if *count < 0 || *count as u128 > MAX_LOOP_ITERATIONS as u128 {
        return Err("repeat count must be between 0 and 100000".to_owned());
    }
    let count = *count as usize;
    if let Value::String(value) = value {
        if value.len().saturating_mul(count) > MAX_STRING_BYTES {
            return Err("repeated string exceeds the 1000000 byte safety limit".to_owned());
        }
        return Ok(Value::String(value.repeat(count)));
    }
    Ok(Value::Array(Rc::new(RefCell::new(vec![
        value.clone();
        count
    ]))))
}

fn type_predicate(
    arguments: Vec<Value>,
    predicate: impl FnOnce(&Value) -> bool,
) -> Result<Value, String> {
    let [value] = arguments.as_slice() else {
        return Err("type predicate expects exactly one value".to_owned());
    };
    Ok(Value::Bool(predicate(value)))
}

fn merge_maps(arguments: Vec<Value>) -> Result<Value, String> {
    if arguments.is_empty() {
        return Err("merge expects at least one map".to_owned());
    }
    let mut merged = BTreeMap::new();
    for value in arguments {
        let Value::Map(map) = value else {
            return Err("merge arguments must all be maps".to_owned());
        };
        merged.extend(map.borrow().clone());
    }
    if merged.len() > MAX_LOOP_ITERATIONS {
        return Err("merged map exceeds the 100000 item safety limit".to_owned());
    }
    Ok(Value::Map(Rc::new(RefCell::new(merged))))
}

fn copy_value(arguments: Vec<Value>) -> Result<Value, String> {
    let [value] = arguments.as_slice() else {
        return Err("copy expects exactly one value".to_owned());
    };
    Ok(match value {
        Value::Array(values) => Value::Array(Rc::new(RefCell::new(values.borrow().clone()))),
        Value::Set(values) => Value::Set(Rc::new(RefCell::new(values.borrow().clone()))),
        Value::Map(values) => Value::Map(Rc::new(RefCell::new(values.borrow().clone()))),
        value => value.clone(),
    })
}

fn slice_index(index: i64, length: usize) -> usize {
    let length = length as i64;
    if index < 0 {
        length.saturating_add(index).clamp(0, length) as usize
    } else {
        index.min(length) as usize
    }
}

fn insertion_index(index: i64, length: usize) -> usize {
    let length = length as i64;
    if index < 0 {
        length.saturating_add(index).clamp(0, length) as usize
    } else {
        index.min(length) as usize
    }
}

fn assert_equal(arguments: Vec<Value>, should_equal: bool) -> Result<Value, String> {
    match arguments.as_slice() {
        [left, right] if (left == right) == should_equal => Ok(Value::Null),
        [_, _] if should_equal => Err("assert_eq failed".to_owned()),
        [_, _] => Err("assert_ne failed".to_owned()),
        [left, right, message] if (left == right) == should_equal => Ok(Value::Null),
        [_, _, message] => Err(format!(
            "{} failed: {message}",
            if should_equal {
                "assert_eq"
            } else {
                "assert_ne"
            }
        )),
        _ => Err("assert_eq/assert_ne expect two values and an optional message".to_owned()),
    }
}

fn assert_approx(arguments: Vec<Value>) -> Result<Value, String> {
    let (left, right, tolerance) = match arguments.as_slice() {
        [left, right] => (left, right, 1e-9),
        [left, right, Value::Integer(tolerance)] => (left, right, *tolerance as f64),
        [left, right, Value::Float(tolerance)] => (left, right, *tolerance),
        _ => return Err("assert_approx expects two numbers and an optional tolerance".to_owned()),
    };
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err("assert_approx tolerance must be a finite nonnegative number".to_owned());
    }
    let left = as_number(left).ok_or("assert_approx expects numeric values")?;
    let right = as_number(right).ok_or("assert_approx expects numeric values")?;
    if (left - right).abs() <= tolerance {
        Ok(Value::Null)
    } else {
        Err(format!(
            "assert_approx failed: {left} differs from {right} by more than {tolerance}"
        ))
    }
}

fn extreme(arguments: Vec<Value>, choose_max: bool) -> Result<Value, String> {
    let values = if arguments.len() == 1 {
        iterable_values(arguments.into_iter().next().unwrap_or(Value::Null))?
    } else {
        arguments
    };
    let mut values = values.into_iter();
    let mut best = values
        .next()
        .ok_or_else(|| "min/max requires at least one value".to_owned())?;
    for value in values {
        let ordering = order_values(&value, &best)?;
        if (choose_max && ordering.is_gt()) || (!choose_max && ordering.is_lt()) {
            best = value;
        }
    }
    Ok(best)
}

fn sum_values(arguments: Vec<Value>) -> Result<Value, String> {
    let [iterable] = arguments.as_slice() else {
        return Err("sum expects exactly one iterable".to_owned());
    };
    let values = iterable_values(iterable.clone())?;
    if values.len() > MAX_LOOP_ITERATIONS {
        return Err("sum exceeds the 100000 item safety limit".to_owned());
    }
    values
        .into_iter()
        .try_fold(Value::Integer(0), |sum, value| {
            if as_number(&value).is_none() {
                return Err("sum values must be numbers".to_owned());
            }
            binary("+", sum, value)
        })
}

fn round_value(arguments: Vec<Value>) -> Result<Value, String> {
    let [value] = arguments.as_slice() else {
        return Err("round expects exactly one number".to_owned());
    };
    match value {
        Value::Integer(value) => Ok(Value::Integer(*value)),
        Value::Float(value) if value.is_finite() => {
            let rounded = value.round();
            if rounded >= i64::MIN as f64 && rounded < -(i64::MIN as f64) {
                Ok(Value::Integer(rounded as i64))
            } else {
                Err("rounded value is outside the signed 64-bit integer range".to_owned())
            }
        }
        _ => Err("round expects a finite number".to_owned()),
    }
}

fn integral_float(arguments: Vec<Value>, round_up: bool) -> Result<Value, String> {
    let function = if round_up { "ceil" } else { "floor" };
    let [value] = arguments.as_slice() else {
        return Err(format!("{function} expects exactly one number"));
    };
    if let Value::Integer(value) = value {
        return Ok(Value::Integer(*value));
    }
    let value = as_number(value).ok_or_else(|| format!("{function} expects a number"))?;
    let result = if round_up {
        value.ceil()
    } else {
        value.floor()
    };
    if !result.is_finite() || result < i64::MIN as f64 || result >= -(i64::MIN as f64) {
        return Err(format!(
            "{function} result is outside the signed 64-bit range"
        ));
    }
    Ok(Value::Integer(result as i64))
}

fn clamp_value(arguments: Vec<Value>) -> Result<Value, String> {
    let [value, minimum, maximum] = arguments.as_slice() else {
        return Err("clamp expects a value, a minimum, and a maximum".to_owned());
    };
    if order_values(minimum, maximum)?.is_gt() {
        return Err("clamp minimum cannot exceed its maximum".to_owned());
    }
    if order_values(value, minimum)?.is_lt() {
        Ok(minimum.clone())
    } else if order_values(value, maximum)?.is_gt() {
        Ok(maximum.clone())
    } else {
        Ok(value.clone())
    }
}

fn first_or_last(arguments: Vec<Value>, last: bool) -> Result<Value, String> {
    let [iterable] = arguments.as_slice() else {
        return Err(if last {
            "last expects exactly one iterable".to_owned()
        } else {
            "first expects exactly one iterable".to_owned()
        });
    };
    let values = iterable_values(iterable.clone())?;
    Ok(if last {
        values.last().cloned()
    } else {
        values.first().cloned()
    }
    .unwrap_or(Value::Null))
}

fn transform_iterable(
    arguments: Vec<Value>,
    transform: impl FnOnce(Vec<Value>) -> Result<Vec<Value>, String>,
) -> Result<Value, String> {
    let [iterable] = arguments.as_slice() else {
        return Err("collection operation expects exactly one iterable".to_owned());
    };
    let values = iterable_values(iterable.clone())?;
    if values.len() > MAX_LOOP_ITERATIONS {
        return Err("collection exceeds the 100000 item safety limit".to_owned());
    }
    Ok(Value::Array(Rc::new(RefCell::new(transform(values)?))))
}

fn sort_values(mut values: Vec<Value>) -> Result<Vec<Value>, String> {
    if values.len() > MAX_LOOP_ITERATIONS {
        return Err("sort exceeds the 100000 item safety limit".to_owned());
    }
    if let Some(first) = values.first() {
        for value in values.iter().skip(1) {
            order_values(first, value)?;
        }
    }
    values.sort_by(|left, right| {
        order_values(left, right).expect("sort inputs were validated for comparability")
    });
    Ok(values)
}

fn order_values(left: &Value, right: &Value) -> Result<std::cmp::Ordering, String> {
    match (left, right) {
        (Value::Integer(left), Value::Integer(right)) => Ok(left.cmp(right)),
        (Value::Integer(left), Value::Float(right)) => integer_float_order(*left, *right),
        (Value::Float(left), Value::Integer(right)) => {
            integer_float_order(*right, *left).map(std::cmp::Ordering::reverse)
        }
        (Value::String(left), Value::String(right)) => Ok(left.cmp(right)),
        _ if as_number(left).is_some() && as_number(right).is_some() => as_number(left)
            .and_then(|left| as_number(right).and_then(|right| left.partial_cmp(&right)))
            .ok_or_else(|| "cannot order NaN values".to_owned()),
        _ => Err(format!(
            "values of type '{}' and '{}' cannot be ordered",
            left.type_name(),
            right.type_name()
        )),
    }
}

fn unique_values(values: Vec<Value>) -> Vec<Value> {
    let mut unique = Vec::new();
    let mut primitive_keys = HashSet::new();
    for value in values {
        if let Some(key) = primitive_key(&value) {
            if primitive_keys.insert(key) {
                unique.push(value);
            }
        } else if !unique.contains(&value) {
            unique.push(value);
        }
    }
    unique
}

fn primitive_key(value: &Value) -> Option<String> {
    match value {
        Value::Null => Some("null".to_owned()),
        Value::Bool(value) => Some(format!("bool:{value}")),
        Value::Integer(value) => Some(format!("number:int:{value}")),
        Value::Float(value) if value.is_finite() => {
            if *value >= i64::MIN as f64 && *value < -(i64::MIN as f64) && value.fract() == 0.0 {
                Some(format!("number:int:{}", *value as i64))
            } else {
                let value = if *value == 0.0 { 0.0 } else { *value };
                Some(format!("number:float:{:016x}", value.to_bits()))
            }
        }
        Value::String(value) => Some(format!("string:{value:?}")),
        Value::EnumMember(name, variant) => Some(format!("enum:{name}:{variant}")),
        _ => None,
    }
}

fn enumerate_values(arguments: Vec<Value>) -> Result<Value, String> {
    let [iterable] = arguments.as_slice() else {
        return Err("enumerate expects exactly one iterable".to_owned());
    };
    let values = iterable_values(iterable.clone())?;
    if values.len() > MAX_LOOP_ITERATIONS {
        return Err("enumerate exceeds the 100000 item safety limit".to_owned());
    }
    Ok(Value::Array(Rc::new(RefCell::new(
        values
            .into_iter()
            .enumerate()
            .map(|(index, value)| Value::Tuple(vec![Value::Integer(index as i64), value]))
            .collect(),
    ))))
}

fn zip_values(arguments: Vec<Value>) -> Result<Value, String> {
    let [left, right] = arguments.as_slice() else {
        return Err("zip expects exactly two iterables".to_owned());
    };
    let left = iterable_values(left.clone())?;
    let right = iterable_values(right.clone())?;
    if left.len() > MAX_LOOP_ITERATIONS || right.len() > MAX_LOOP_ITERATIONS {
        return Err("zip exceeds the 100000 item safety limit".to_owned());
    }
    Ok(Value::Array(Rc::new(RefCell::new(
        left.into_iter()
            .zip(right)
            .map(|(left, right)| Value::Tuple(vec![left, right]))
            .collect(),
    ))))
}

fn all_or_any(builtin: Builtin, arguments: Vec<Value>) -> Result<Value, String> {
    let [iterable] = arguments.as_slice() else {
        return Err("all/any expects exactly one iterable".to_owned());
    };
    let values = iterable_values(iterable.clone())?;
    if values.len() > MAX_LOOP_ITERATIONS {
        return Err("all/any exceeds the 100000 item safety limit".to_owned());
    }
    let result = if builtin == Builtin::All {
        values.iter().all(truthy)
    } else {
        values.iter().any(truthy)
    };
    Ok(Value::Bool(result))
}

fn join_values(arguments: Vec<Value>) -> Result<Value, String> {
    let [Value::String(separator), iterable] = arguments.as_slice() else {
        return Err("join expects a string separator and an iterable of strings".to_owned());
    };
    let values = iterable_values(iterable.clone())?;
    if values.len() > MAX_LOOP_ITERATIONS {
        return Err("join exceeds the 100000 item safety limit".to_owned());
    }
    let strings = values
        .into_iter()
        .map(|value| match value {
            Value::String(value) => Ok(value),
            value => Err(format!(
                "join expected strings, received '{}'",
                value.type_name()
            )),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Value::String(strings.join(separator)))
}

fn split_value(arguments: Vec<Value>) -> Result<Value, String> {
    match arguments.as_slice() {
        [Value::String(value)] => Ok(string_array(
            value.split_whitespace().map(str::to_owned).collect(),
        )),
        [Value::String(value), Value::String(separator)] if !separator.is_empty() => Ok(
            string_array(value.split(separator).map(str::to_owned).collect()),
        ),
        [Value::String(_), Value::String(_)] => Err("split separator cannot be empty".to_owned()),
        [Value::String(_), _] => Err("split separator must be a string".to_owned()),
        [_] => Err("split expects a string".to_owned()),
        _ => Err("split expects a string and optional separator".to_owned()),
    }
}

fn replace_value(arguments: Vec<Value>) -> Result<Value, String> {
    match arguments.as_slice() {
        [Value::String(value), Value::String(from), Value::String(to)] => {
            Ok(Value::String(value.replace(from, to)))
        }
        [_, _, _] => Err("replace expects three strings".to_owned()),
        _ => Err("replace expects a string, search string, and replacement".to_owned()),
    }
}

fn starts_or_ends_with(builtin: Builtin, arguments: Vec<Value>) -> Result<Value, String> {
    let [Value::String(value), Value::String(prefix)] = arguments.as_slice() else {
        return Err("starts_with/ends_with expect two strings".to_owned());
    };
    Ok(Value::Bool(if builtin == Builtin::StartsWith {
        value.starts_with(prefix)
    } else {
        value.ends_with(prefix)
    }))
}

fn map_entries(builtin: Builtin, arguments: Vec<Value>) -> Result<Value, String> {
    let [Value::Map(map)] = arguments.as_slice() else {
        return Err("keys/values/items expect exactly one map".to_owned());
    };
    let values = match builtin {
        Builtin::Keys => map.borrow().keys().cloned().map(Value::String).collect(),
        Builtin::Values => map.borrow().values().cloned().collect(),
        Builtin::Items => map
            .borrow()
            .iter()
            .map(|(key, value)| Value::Tuple(vec![Value::String(key.clone()), value.clone()]))
            .collect(),
        _ => unreachable!(),
    };
    Ok(Value::Array(Rc::new(RefCell::new(values))))
}

fn is_empty(value: &Value) -> Result<bool, String> {
    match value {
        Value::Array(values) | Value::Set(values) => Ok(values.borrow().is_empty()),
        Value::Tuple(values) => Ok(values.is_empty()),
        Value::Map(values) => Ok(values.borrow().is_empty()),
        Value::String(value) => Ok(value.is_empty()),
        value => Err(format!("is_empty does not support {}", value.type_name())),
    }
}

fn json_encode(value: &Value) -> Result<String, String> {
    serde_json::to_string(&value_to_json(value, 0)?)
        .map_err(|error| format!("could not encode JSON: {error}"))
}

fn value_to_json(value: &Value, depth: usize) -> Result<serde_json::Value, String> {
    if depth > 64 {
        return Err("JSON conversion exceeded the 64-level nesting limit".to_owned());
    }
    let next_depth = depth + 1;
    match value {
        Value::Null => Ok(serde_json::Value::Null),
        Value::Bool(value) => Ok(serde_json::Value::Bool(*value)),
        Value::Integer(value) => Ok(serde_json::Value::Number((*value).into())),
        Value::Float(value) => serde_json::Number::from_f64(*value)
            .map(serde_json::Value::Number)
            .ok_or_else(|| "JSON cannot encode a non-finite number".to_owned()),
        Value::String(value) => Ok(serde_json::Value::String(value.clone())),
        Value::EnumMember(name, variant) => {
            Ok(serde_json::Value::String(format!("{name}.{variant}")))
        }
        Value::Array(values) | Value::Set(values) => values
            .borrow()
            .iter()
            .map(|value| value_to_json(value, next_depth))
            .collect::<Result<Vec<_>, _>>()
            .map(serde_json::Value::Array),
        Value::Tuple(values) => values
            .iter()
            .map(|value| value_to_json(value, next_depth))
            .collect::<Result<Vec<_>, _>>()
            .map(serde_json::Value::Array),
        Value::Map(values) => values
            .borrow()
            .iter()
            .map(|(key, value)| value_to_json(value, next_depth).map(|value| (key.clone(), value)))
            .collect::<Result<serde_json::Map<_, _>, _>>()
            .map(serde_json::Value::Object),
        Value::Struct(instance) => instance
            .borrow()
            .fields
            .iter()
            .map(|(key, value)| value_to_json(value, next_depth).map(|value| (key.clone(), value)))
            .collect::<Result<serde_json::Map<_, _>, _>>()
            .map(serde_json::Value::Object),
        _ => Err(format!(
            "JSON cannot encode values of type '{}'",
            value.type_name()
        )),
    }
}

fn json_to_value(value: serde_json::Value) -> Result<Value, String> {
    json_to_value_at_depth(value, 0)
}

fn json_to_value_at_depth(value: serde_json::Value, depth: usize) -> Result<Value, String> {
    if depth > 64 {
        return Err("JSON conversion exceeded the 64-level nesting limit".to_owned());
    }
    let next_depth = depth + 1;
    match value {
        serde_json::Value::Null => Ok(Value::Null),
        serde_json::Value::Bool(value) => Ok(Value::Bool(value)),
        serde_json::Value::Number(value) => value
            .as_i64()
            .map(Value::Integer)
            .or_else(|| value.as_f64().map(Value::Float))
            .ok_or_else(|| "JSON number is outside the supported range".to_owned()),
        serde_json::Value::String(value) => Ok(Value::String(value)),
        serde_json::Value::Array(values) => values
            .into_iter()
            .map(|value| json_to_value_at_depth(value, next_depth))
            .collect::<Result<Vec<_>, _>>()
            .map(|values| Value::Array(Rc::new(RefCell::new(values)))),
        serde_json::Value::Object(values) => values
            .into_iter()
            .map(|(key, value)| json_to_value_at_depth(value, next_depth).map(|value| (key, value)))
            .collect::<Result<BTreeMap<_, _>, _>>()
            .map(|values| Value::Map(Rc::new(RefCell::new(values)))),
    }
}

const MAX_LOOP_ITERATIONS: usize = 100_000;
const MAX_CALL_DEPTH: usize = 64;
const MAX_STRING_BYTES: usize = 1_000_000;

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
            Self::Builtin(_)
            | Self::ArrayMethod(_, _)
            | Self::SetMethod(_, _)
            | Self::MapMethod(_, _)
            | Self::StringMethod(_, _) => "function",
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

fn range(arguments: Vec<Value>, inclusive: bool) -> Result<Value, String> {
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
        if inclusive {
            current <= end
        } else {
            current < end
        }
    } else if inclusive {
        current >= end
    } else {
        current > end
    } {
        if result.len() >= MAX_LOOP_ITERATIONS {
            return Err("range exceeds the 100000 item safety limit".to_owned());
        }
        result.push(Value::Integer(current));
        if inclusive && current == end {
            break;
        }
        let Some(next) = current.checked_add(step) else {
            break;
        };
        current = next;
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
    fn provides_math_and_collection_builtins() {
        let source = r#"
            fn positive(value: int) { return value > 0; }
            fn double(value: int) { return value * 2; }
            fn add(left: int, right: int) { return left + right; }
            print(abs(-7), min([3, 1, 2]), max(3, 8, 2), sum([1, 2, 3]),
                round(2.6), floor(3.9), ceil(3.1), sqrt(81), pow(2, 5), clamp(20, 0, 10));
            print(first("abc"), last("abc"), reverse([1, 2, 3]), sort([3, 1, 2]), unique([1, 1, 2]));
            print(enumerate([4, 5]), zip([1, 2], ["a", "b"]), all([true, 1]), any([null, 2]));
            print(filter(positive, [-1, 0, 2]), transform(double, [1, 2]));
            print(reduce(add, [1, 2, 3], 0));
            assert_eq(2 + 2, 4);
            assert_ne(2, 3);
            assert_approx(0.1 + 0.2, 0.3);
        "#;
        assert_eq!(
            run(source).unwrap().output,
            "7 1 8 6 3 3 4 9 32 10\n\
             a c [3, 2, 1] [1, 2, 3] [1, 2]\n\
             [(0, 4), (1, 5)] [(1, a), (2, b)] true true\n\
             [2] [2, 4]\n\
             6\n"
        );
    }

    #[test]
    fn provides_string_map_and_set_methods() {
        let source = r#"
            var numbers = [3, 1, 2];
            numbers.insert(1, 4);
            numbers.remove(-1);
            numbers.extend([2, 5]);
            numbers.sort();
            numbers.unique();
            let labels = map { name: " Teal ", language: "TX" };
            let colors = set { "blue", "red" };
            colors.add("green");
            let merged = colors.union(set { "red", "yellow" });
            print(numbers, numbers.contains(4), numbers.is_empty);
            print(labels.get("missing", "default"), labels.keys(), labels.values(), labels.items());
            print(labels.has("name"), labels.remove("language"), labels.length);
            print(colors.length, colors.remove("blue"), colors.intersection(merged), merged.difference(colors));
            let clearing = [1];
            clearing.clear();
            labels.clear();
            print(clearing.is_empty, labels.is_empty, colors.contains("red"));
            print("  Teal TX  ".trim().lower(), "a,b,c".split(","));
            print(join("-", ["a", "b"]), replace("teal", "e", "X"), chars("Hi").length);
            print(starts_with("teal", "t"), ends_with("teal", "al"), contains("teal", "ea"));
            print("Teal".starts_with("T"), "Teal".ends_with("al"));
        "#;
        assert_eq!(
            run(source).unwrap().output,
            "[1, 2, 3, 4, 5] true false\n\
             default [language, name] [TX,  Teal ] [(language, TX), (name,  Teal )]\n\
             true TX 1\n\
             3 true set{red, green} set{blue, yellow}\n\
             true true true\n\
             teal tx [a, b, c]\n\
             a-b tXal 2\n\
             true true true\n\
             true true\n"
        );
    }

    #[test]
    fn supports_json_and_unicode_conversion() {
        let source = r#"
            let data = map { score: 42, ok: true };
            let encoded = json_encode(data);
            let decoded = json_decode(encoded);
            print(encoded, decoded["score"], ord("é"), chr(233), json_encode(chars("é")));
        "#;
        assert_eq!(
            run(source).unwrap().output,
            "{\"ok\":true,\"score\":42} 42 233 é [\"é\"]\n"
        );
    }

    #[test]
    fn provides_conversion_sequence_and_type_utilities() {
        let source = r#"
            fn positive(value: int) { return value > 0; }
            fn even(value: int) { return value % 2 == 0; }
            print(to_array("hi"), to_tuple([1, 2]), to_set([1, 1, 2]), to_map([("x", 1)]));
            print(flatten([1, [2, [3]], (4, 5)]), take([1, 2, 3, 4], 2), drop([1, 2, 3, 4], 2));
            print(chunk([1, 2, 3, 4, 5], 2), find(positive, [-1, 0, 2]), find_index(positive, [-1, 0, 2]));
            print(count([1, 2, 1], 1), partition(even, [1, 2, 3, 4]), repeat("x", 3));
            print(is_number(2.5), is_string("x"), is_array([]), is_map(map {}),
                is_set(set {}), is_tuple(()), is_finite(2.0), is_nan(0.0));
            print(repr("hello"), merge(map { a: 1 }, map { a: 2, b: 3 }), range_inclusive(1, 3));
            var original = [1, 2];
            var copied = copy(original);
            copied[0] = 9;
            print(original, copied);
            print([1, 2, 3, 4].slice(1, 3), [1, 1, 2].count(1), [1, 2, 3].take(2));
            assert_ne(9007199254740993, 9007199254740992.0);
            assert_eq(sort([9007199254740993, 9007199254740992.0])[0], 9007199254740992.0);
            print(unique([9007199254740992, 9007199254740993]));
        "#;
        assert_eq!(
            run(source).unwrap().output,
            "[h, i] (1, 2) set{1, 2} map{\"x\": 1}\n\
             [1, 2, 3, 4, 5] [1, 2] [3, 4]\n\
             [[1, 2], [3, 4], [5]] 2 2\n\
             2 ([2, 4], [1, 3]) xxx\n\
             true true true true true true true false\n\
             \"hello\" map{\"a\": 2, \"b\": 3} [1, 2, 3]\n\
             [1, 2] [9, 2]\n\
             [2, 3] 2 [1, 2]\n\
             [9007199254740992, 9007199254740993]\n"
        );
    }

    #[test]
    fn supports_mutating_map_and_string_collection_methods() {
        let source = r#"
            let original = map { a: 1 };
            let combined = merge(original, map { b: 2 });
            let existing = combined.set_default("a", 9);
            let added = combined.set_default("c", 3);
            combined.set("d", 4);
            combined.merge(map { e: 5 });
            let numbers = set { 1, 2, 3 };
            print(numbers.symmetric_difference(set { 3, 4 }));
            print(combined, existing, added);
            print("banana".count("an"), "ha".repeat(3), "123".is_digit(), "Teal".is_alpha());
        "#;
        assert_eq!(
            run(source).unwrap().output,
            "set{1, 2, 4}\n\
             map{\"a\": 1, \"b\": 2, \"c\": 3, \"d\": 4, \"e\": 5} 1 3\n\
             2 hahaha true true\n"
        );
    }

    #[test]
    fn reports_invalid_standard_library_arguments() {
        assert!(run("sqrt(-1);").unwrap_err().contains("negative"));
        assert!(
            run("range_inclusive(1, 3, 0);")
                .unwrap_err()
                .contains("step cannot be zero")
        );
        assert!(
            run("to_map([[1, 2]]);")
                .unwrap_err()
                .contains("string keys")
        );
        assert!(
            run("sort([1, \"x\"]);")
                .unwrap_err()
                .contains("cannot be ordered")
        );
        assert!(
            run("assert(1);")
                .unwrap_err()
                .contains("assert expects a boolean condition")
        );
        assert!(
            run("json_decode(\"[\");")
                .unwrap_err()
                .contains("invalid JSON")
        );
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
