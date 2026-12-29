pub mod emit;
pub mod parse;
pub mod typ;

use emit::{ABIConfig, Assembly, Frame, IR, Type as BasicType};

use clap::Parser;
use derive_new::new;
use indexmap::{IndexMap, IndexSet};
use serde::Deserialize;
use std::fs::{File, read_to_string};
use std::process::exit;
use std::{io::Write, path::Path, thread::Builder};
use unwrap_enum::{EnumAs, EnumIs};

#[derive(Clone, Debug, EnumAs)]
pub enum Expr {
    // Literal
    Integer(i64),
    Float(f64),
    String(String),
    Variable(String),
    Apply(Box<Expr>, Vec<Expr>),
    Let(Box<Expr>, Box<Expr>, Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
    Kind(Type),
}

#[derive(Clone, Debug, Default)]
pub struct Context {
    local: Lexical,
    template: Map<(Vec<Expr>, Expr)>,
    extrn: IndexSet<String>,
    define: Map<Frame>,
}

#[derive(Clone, Debug, Default)]
pub struct Lexical {
    var: Vec<Type>,
    bind: Map<Type>,
    lib: Map<Type>,
    scope: Map<(Type, usize)>,
    idx: usize,
}

type Map<T> = IndexMap<String, T>;

#[derive(Clone, Debug, EnumIs, EnumAs)]
pub enum Type {
    Integer,
    Float,
    String,
    Variable(usize),
    Symbol(Box<Type>),
    Function(String, Box<Type>, Vec<Type>),
    Callable(Vec<Type>),
}

#[derive(Clone, Debug)]
pub enum CompileError {
    Shortage(usize, usize),
    Undefined(String),
    Mismatch(Type, Type),
    Solve(Type),
    Invalid,
}

#[derive(Clone, Debug)]
pub enum ParseError {
    Expected(String),
    Unknown(String),
}

/// Mq Compiler
#[derive(Parser, Debug)]
#[command(version, about)]
struct Mq {
    src: String,
    #[arg(long)]
    abi: String,
}

fn main() {
    macro_rules! ok {
        ($val: expr) => {{
            $val.unwrap_or_else(|err| {
                eprintln!("Error! {err:?}");
                exit(1)
            })
        }};
    }
    let compile = || {
        let args = Mq::parse();
        macro_rules! read {
            ($arg: ident) => {{ ok!(read_to_string(&args.$arg)) }};
        }
        let (expr, config) = (Expr::parse(&read!(src)), toml::from_str(&read!(abi)));
        let asm = ok!(ok!(expr).compile(ok!(config)));

        let file = Path::new(&args.src).with_extension("asm");
        ok!(ok!(File::create(file)).write_all(asm.as_bytes()));
    };
    let proc = Builder::new()
        .name("mq_compile".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(compile);
    ok!(ok!(proc).join());
}
