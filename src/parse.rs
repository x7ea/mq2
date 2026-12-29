use crate::*;

impl Expr {
    pub fn parse(src: &str) -> Result<Expr, ParseError> {
        let tok = lexer(&src, " ");
        let src = src.trim().to_string();
        if let Ok(int) = src.parse() {
            Ok(Expr::Integer(int))
        } else if let Ok(float) = src.parse() {
            Ok(Expr::Float(float))
        } else if let Ok(typ) = Type::parse(&src) {
            Ok(Expr::Kind(typ))
        } else if let Some(src) = prefix!("let", src) {
            let (bind, expr) = split!(src, " in")?;
            let (name, value) = split!(&bind, " = ")?;
            Ok(Expr::Let(parse!(name), parse!(value), parse!(expr)))
        } else if tok.len() >= 3 {
            let pos: usize = tok.len() - 2;
            let lhs = parse!(&tok[..pos].join(" "));
            let rhs = parse!(&tok[pos + 1]);
            macro_rules! op {
                ($($op: pat => $expr: ident ,)*) => {
                    match tok[pos].as_str() {
                        $($op => Ok(Expr::$expr(lhs, rhs)),)*
                        op => Err(ParseError::Unknown(op.to_string()))
                    }
                };
            }
            op!("+" => Add, )
        } else if let Some(src) = surround!("(", src, ")") {
            Expr::parse(src)
        } else if let Ok((func, args)) = surround!(&src, "(", ")") {
            Ok(Expr::Apply(parse!(&func), serial!(&args, Expr::parse)))
        } else if let Some(src) = surround!("\"", src, "\"") {
            Ok(Expr::String(src.to_string()))
        } else {
            let name = src.strip_prefix("r#").unwrap_or(&src);
            match name.chars().all(|x| x == '_' || x.is_alphanumeric()) {
                true => Ok(Expr::Variable(name.to_string())),
                false => Err(ParseError::Unknown(src)),
            }
        }
    }
}

impl Type {
    pub fn parse(src: &str) -> Result<Type, ParseError> {
        match src.trim() {
            "Int" => Ok(Type::Integer),
            "Float" => Ok(Type::Float),
            "Str" => Ok(Type::String),
            src => Err(ParseError::Unknown(src.to_owned())),
        }
    }
}

fn lexer(src: &str, del: &str) -> Vec<String> {
    let chars = src.chars().collect::<Vec<char>>();
    let (mut depth, mut idx, mut quote, mut esc) = (0, 0, false, false);
    let (mut tok, mut cur) = (Vec::new(), String::new());
    while let Some(c) = chars.get(idx) {
        if esc {
            (cur.push(*c), esc = false, idx += 1);
            continue;
        }
        match c {
            '"' => void!((quote = !quote, cur.push(*c))),
            '\\' if quote => void!((cur.push(*c), esc = true)),
            '(' | '{' | '[' if !quote => {
                if c.to_string() == del && depth == 0 {
                    (tok.push(cur.clone()), cur.clear());
                }
                (cur.push(*c), depth += 1);
            }
            ')' | '}' | ']' if !quote => void!((cur.push(*c), depth -= 1)),
            _ if src.get(idx..idx + del.len()) == Some(del) => {
                if esc || quote || depth != 0 {
                    cur += del;
                } else if !cur.is_empty() {
                    (tok.push(cur.clone()), cur.clear());
                }
                idx += del.len();
                continue;
            }
            _ => cur.push(*c),
        }
        idx += 1
    }
    if !cur.is_empty() {
        (tok.push(cur.clone()), cur.clear());
    }
    tok
}

#[macro_export]
macro_rules! parse {
    ($src: expr) => {{ (ptr!(Expr::parse(&$src)?)) }};
}
#[macro_export]
macro_rules! prefix {
    ($x: literal, $src: expr) => {{ $src.strip_prefix(&asm!("{} ", $x)) }};
}
#[macro_export]
macro_rules! serial {
    ($arr: expr, $lambda: expr) => {{ remap!(lexer($arr, ","), |x| $lambda(&x)) }};
}

#[macro_export]
macro_rules! surround {
    ($ls: literal, $x: expr, $rs: literal) => {{ $x.strip_prefix($ls).and_then(|x| x.strip_suffix($rs)) }};
    ($ls: literal, $rs: literal, $x: expr) => {{ $x.trim().strip_suffix($rs).and_then(|x| x.split_once($ls)) }};
    ($src: expr, $ls: literal, $rs: literal) => {{ rsplit!($src, &$ls).and_then(|(f, args)| Ok((f, args[1..args.len() - 1].to_string()))) }};
}

#[macro_export]
macro_rules! key_value {
    ($args: expr) => {{
        let mut map = IndexMap::new();
        for arg in lexer($args, ",") {
            let (name, typ) = split!(&arg, ":")?;
            map.insert(name.trim().to_string(), Expr::parse(&typ)?);
        }
        map
    }};
}

#[macro_export]
macro_rules! __split {
    ($tok: expr, $del: expr, $f: expr) => {{
        match lexer($tok, $del) {
            tok if tok.len() >= 2 => Ok($f(&tok, $del.to_string())),
            _ => Err(ParseError::Expected($del.trim().to_string())),
        }
    }};
}

fn left(tok: &[String], del: String) -> (String, String) {
    (tok[0].clone(), tok[1..].join(&del))
}
fn right(tok: &[String], del: String) -> (String, String) {
    (tok[..tok.len() - 1].join(&del), tok[tok.len() - 1].clone())
}

#[macro_export]
macro_rules! split {
    ($token: expr, $del: expr) => {{ __split!($token, $del, $crate::parse::left) }};
}
#[macro_export]
macro_rules! rsplit {
    ($token: expr, $del: expr) => {{ __split!($token, $del, $crate::parse::right) }};
}
