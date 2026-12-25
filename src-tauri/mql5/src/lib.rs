//! Translates the portable subset of Rust (`domain/src/portable`) to MQL5.
//!
//! It refuses what it doesn't know, with the line, rather than guess.

pub mod parity;

use std::collections::HashSet;
use syn::{BinOp, Block, Expr, FnArg, Item, Lit, Pat, RangeLimits, ReturnType, Stmt, Type, UnOp, spanned::Spanned};

/// Put before every function, so that none collides with an MQL5 one.
const PREFIX: &str = "sd_";

const RESERVED: &[&str] = &[
    "char",
    "short",
    "int",
    "long",
    "uchar",
    "ushort",
    "uint",
    "ulong",
    "float",
    "double",
    "string",
    "color",
    "datetime",
    "void",
    "class",
    "input",
    "sinput",
    "group",
    "new",
    "delete",
    "this",
    "operator",
    "template",
    "switch",
    "case",
    "default",
    "do",
    "virtual",
    "public",
    "private",
    "protected",
    "export",
    "import",
];

#[derive(Debug, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for Error {}

type Result<T> = std::result::Result<T, Error>;

fn refuse<T>(at: &impl Spanned, message: impl Into<String>) -> Result<T> {
    Err(Error { line: at.span().start().line, message: message.into() })
}

/// The functions of one source file, in order. `use` lines are left out: MQL5 has one namespace.
pub fn translate(source: &str) -> Result<String> {
    let file = syn::parse_file(source).map_err(|e| Error { line: e.span().start().line, message: e.to_string() })?;
    let mut out = String::new();
    for item in &file.items {
        match item {
            Item::Use(_) => {}
            Item::Fn(function) => {
                let mut names = HashSet::new();
                let params = function
                    .sig
                    .inputs
                    .iter()
                    .map(|arg| match arg {
                        FnArg::Typed(typed) => parameter(&binding(&typed.pat, &mut names)?, &typed.ty),
                        FnArg::Receiver(_) => refuse(arg, "methods are not portable"),
                    })
                    .collect::<Result<Vec<_>>>()?;
                if !function.sig.generics.params.is_empty() {
                    return refuse(&function.sig, "generics are not portable");
                }
                let returns = match &function.sig.output {
                    ReturnType::Default => "void",
                    ReturnType::Type(_, ty) => scalar(ty)?,
                };
                out += &format!("{returns} {PREFIX}{}({})\n", function.sig.ident, params.join(", "));
                out += &block(&function.block, returns != "void", 0, &mut names)?;
                out += "\n";
            }
            other => return refuse(other, "only functions and `use` lines are portable"),
        }
    }
    Ok(out)
}

fn binding(pat: &Pat, names: &mut HashSet<String>) -> Result<String> {
    let Pat::Ident(ident) = pat else {
        return refuse(pat, "bind one plain name");
    };
    let name = ident.ident.to_string();
    if RESERVED.contains(&name.as_str()) {
        return refuse(pat, format!("`{name}` is a word of MQL5"));
    }
    // MQL5 won't declare a name twice where Rust would shadow it.
    if !names.insert(name.clone()) {
        return refuse(pat, format!("`{name}` is bound twice"));
    }
    Ok(name)
}

fn scalar(ty: &Type) -> Result<&'static str> {
    if let Type::Path(path) = ty
        && let Some(ident) = path.path.get_ident()
    {
        match ident.to_string().as_str() {
            "f64" => return Ok("double"),
            "i32" | "usize" => return Ok("int"),
            "bool" => return Ok("bool"),
            _ => {}
        }
    }
    refuse(ty, "the portable types are f64, i32, usize and bool")
}

fn parameter(name: &str, ty: &Type) -> Result<String> {
    let Type::Reference(reference) = ty else {
        return Ok(format!("{} {name}", scalar(ty)?));
    };
    let Type::Slice(slice) = &*reference.elem else {
        return refuse(ty, "only slices are passed by reference");
    };
    let constant = if reference.mutability.is_some() { "" } else { "const " };
    Ok(format!("{constant}{} &{name}[]", scalar(&slice.elem)?))
}

fn pad(depth: usize) -> String {
    "   ".repeat(depth)
}

/// `returns` says whether a final expression without `;` is the value of the function.
fn block(block: &Block, returns: bool, depth: usize, names: &mut HashSet<String>) -> Result<String> {
    let outer = names.clone();
    let mut out = format!("{}{{\n", pad(depth));
    for (i, statement) in block.stmts.iter().enumerate() {
        let tail = returns && i + 1 == block.stmts.len();
        out += &match statement {
            Stmt::Local(local) => declaration(local, depth + 1, names)?,
            Stmt::Expr(e, semi) => match e {
                Expr::If(_) | Expr::ForLoop(_) | Expr::While(_) => flow(e, depth + 1, names)?,
                _ if tail && semi.is_none() => format!("{}return {};\n", pad(depth + 1), expression(e)?),
                _ => format!("{}{};\n", pad(depth + 1), expression(e)?),
            },
            other => return refuse(other, "items and macros are not portable here"),
        };
    }
    *names = outer;
    Ok(out + &pad(depth) + "}\n")
}

fn declaration(local: &syn::Local, depth: usize, names: &mut HashSet<String>) -> Result<String> {
    let Pat::Type(typed) = &local.pat else {
        return refuse(local, "give every `let` its type");
    };
    let Some(init) = &local.init else {
        return refuse(local, "give every `let` a value");
    };
    if init.diverge.is_some() {
        return refuse(local, "`let else` is not portable");
    }
    let indent = pad(depth);
    // `Vec<T> = vec![value; length]`
    if let Type::Path(path) = &*typed.ty
        && let Some(last) = path.path.segments.last()
        && last.ident == "Vec"
    {
        let syn::PathArguments::AngleBracketed(arguments) = &last.arguments else {
            return refuse(typed, "say what the Vec holds");
        };
        let Some(syn::GenericArgument::Type(element)) = arguments.args.first() else {
            return refuse(typed, "say what the Vec holds");
        };
        let Expr::Macro(made) = &*init.expr else {
            return refuse(local, "make a Vec with vec![value; length]");
        };
        let Ok(Expr::Repeat(repeat)) = syn::parse_str::<Expr>(&format!("[{}]", made.mac.tokens)) else {
            return refuse(local, "make a Vec with vec![value; length]");
        };
        let name = binding(&typed.pat, names)?;
        let (value, length) = (expression(&repeat.expr)?, expression(&repeat.len)?);
        return Ok(format!(
            "{indent}{} {name}[];\n{indent}ArrayResize({name}, {length});\n{indent}ArrayInitialize({name}, {value});\n",
            scalar(element)?
        ));
    }
    let kind = scalar(&typed.ty)?;
    let value = expression(&init.expr)?;
    let name = binding(&typed.pat, names)?;
    Ok(format!("{indent}{kind} {name} = {value};\n"))
}

fn flow(e: &Expr, depth: usize, names: &mut HashSet<String>) -> Result<String> {
    let indent = pad(depth);
    match e {
        Expr::If(i) => {
            let mut out = format!("{indent}if({})\n{}", expression(&i.cond)?, block(&i.then_branch, false, depth, names)?);
            if let Some((_, otherwise)) = &i.else_branch {
                out += &format!("{indent}else\n");
                out += &match &**otherwise {
                    Expr::Block(b) => block(&b.block, false, depth, names)?,
                    nested => flow(nested, depth, names)?,
                };
            }
            Ok(out)
        }
        Expr::While(w) => Ok(format!("{indent}while({})\n{}", expression(&w.cond)?, block(&w.body, false, depth, names)?)),
        Expr::ForLoop(f) => {
            let mut range = &*f.expr;
            while let Expr::Paren(p) = range {
                range = &p.expr;
            }
            let Expr::Range(range) = range else {
                return refuse(f, "`for` runs over a range of numbers");
            };
            let (Some(start), Some(end)) = (&range.start, &range.end) else {
                return refuse(f, "give the range both ends");
            };
            let compare = match range.limits {
                RangeLimits::HalfOpen(_) => "<",
                RangeLimits::Closed(_) => "<=",
            };
            let outer = names.clone();
            let i = binding(&f.pat, names)?;
            // The end is read once, as Rust does.
            let out = format!(
                "{indent}for(int {i} = {}, {i}_end = {}; {i} {compare} {i}_end; {i}++)\n{}",
                expression(start)?,
                expression(end)?,
                block(&f.body, false, depth, names)?
            );
            *names = outer;
            Ok(out)
        }
        other => refuse(other, "not portable"),
    }
}

/// The single expression of `{ x }`, for `if` used as a value.
fn only(block: &Block) -> Result<String> {
    match block.stmts.as_slice() {
        [Stmt::Expr(e, None)] => expression(e),
        _ => refuse(block, "an `if` used as a value holds one expression on each side"),
    }
}

fn expression(e: &Expr) -> Result<String> {
    Ok(match e {
        Expr::Lit(l) => match &l.lit {
            Lit::Int(n) => n.base10_digits().to_string(),
            Lit::Float(n) => n.base10_digits().to_string(),
            Lit::Bool(b) => b.value.to_string(),
            _ => return refuse(e, "only numbers and booleans are portable"),
        },
        Expr::Path(p) => match p.path.get_ident() {
            Some(name) => name.to_string(),
            None => return refuse(e, "paths such as f64::NAN are not portable"),
        },
        Expr::Paren(p) => expression(&p.expr)?,
        Expr::Reference(r) => expression(&r.expr)?,
        Expr::Index(i) => format!("{}[{}]", expression(&i.expr)?, expression(&i.index)?),
        Expr::Cast(c) => format!("(({})({}))", scalar(&c.ty)?, expression(&c.expr)?),
        Expr::Unary(u) => match u.op {
            UnOp::Neg(_) => format!("(-{})", expression(&u.expr)?),
            UnOp::Not(_) => format!("(!{})", expression(&u.expr)?),
            _ => return refuse(e, "not portable"),
        },
        Expr::Binary(b) => {
            let (left, right) = (expression(&b.left)?, expression(&b.right)?);
            let (op, assigns) = match b.op {
                BinOp::Add(_) => ("+", false),
                BinOp::Sub(_) => ("-", false),
                BinOp::Mul(_) => ("*", false),
                BinOp::Div(_) => ("/", false),
                BinOp::Rem(_) => ("%", false),
                BinOp::And(_) => ("&&", false),
                BinOp::Or(_) => ("||", false),
                BinOp::Eq(_) => ("==", false),
                BinOp::Ne(_) => ("!=", false),
                BinOp::Lt(_) => ("<", false),
                BinOp::Le(_) => ("<=", false),
                BinOp::Gt(_) => (">", false),
                BinOp::Ge(_) => (">=", false),
                BinOp::AddAssign(_) => ("+=", true),
                BinOp::SubAssign(_) => ("-=", true),
                BinOp::MulAssign(_) => ("*=", true),
                BinOp::DivAssign(_) => ("/=", true),
                _ => return refuse(e, "this operator is not portable"),
            };
            if assigns { format!("{left} {op} {right}") } else { format!("({left} {op} {right})") }
        }
        Expr::Assign(a) => format!("{} = {}", expression(&a.left)?, expression(&a.right)?),
        Expr::If(i) => match &i.else_branch {
            Some((_, otherwise)) => match &**otherwise {
                Expr::Block(b) => {
                    format!("({} ? {} : {})", expression(&i.cond)?, only(&i.then_branch)?, only(&b.block)?)
                }
                _ => return refuse(e, "an `if` used as a value has a plain `else`"),
            },
            None => return refuse(e, "an `if` used as a value needs an `else`"),
        },
        Expr::MethodCall(m) => {
            let receiver = expression(&m.receiver)?;
            let arguments = m.args.iter().map(expression).collect::<Result<Vec<_>>>()?;
            match (m.method.to_string().as_str(), arguments.as_slice()) {
                ("len", []) => format!("ArraySize({receiver})"),
                ("sqrt", []) => format!("MathSqrt({receiver})"),
                ("abs", []) => format!("MathAbs({receiver})"),
                ("max", [other]) => format!("MathMax({receiver}, {other})"),
                ("min", [other]) => format!("MathMin({receiver}, {other})"),
                (name, _) => return refuse(e, format!("`.{name}()` is not portable")),
            }
        }
        Expr::Call(c) => {
            let Expr::Path(p) = &*c.func else {
                return refuse(e, "call portable functions by name");
            };
            let Some(name) = p.path.get_ident() else {
                return refuse(e, "call portable functions by name");
            };
            let arguments = c.args.iter().map(expression).collect::<Result<Vec<_>>>()?;
            format!("{PREFIX}{name}({})", arguments.join(", "))
        }
        Expr::Return(r) => match &r.expr {
            Some(value) => format!("return {}", expression(value)?),
            None => "return".into(),
        },
        Expr::Break(_) => "break".into(),
        Expr::Continue(_) => "continue".into(),
        other => return refuse(other, "not portable"),
    })
}

/// The files that make up `SignalDesk.mqh`, each after those it calls.
const SOURCES: &[(&str, &str)] = &[
    ("indicators.rs", include_str!("../../domain/src/portable/indicators.rs")),
    ("session.rs", include_str!("../../domain/src/portable/session.rs")),
    ("ma_crossover.rs", include_str!("../../domain/src/portable/ma_crossover.rs")),
    ("rules.rs", include_str!("../../domain/src/portable/rules.rs")),
    ("vwap_pullback.rs", include_str!("../../domain/src/portable/vwap_pullback.rs")),
];

pub fn include_file() -> Result<String> {
    let mut out = String::from("// Generated from src-tauri/domain/src/portable by signaldesk-mql5. Do not edit.\n#property strict\n\n");
    for (name, source) in SOURCES {
        out += &format!("// {name}\n{}", translate(source)?);
    }
    Ok(out)
}
