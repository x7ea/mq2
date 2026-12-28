use crate::*;

impl Expr {
    pub fn compile(&self, abi: ABIConfig) -> Result<String, CompileError> {
        let mut ctx = Context::default();
        let entry_point = {
            let main = Expr::Apply(var!("main"), vec![]);
            Expr::Let(ptr!(main), ptr!(self), ptr!(main))
        };
        entry_point.infer(&mut ctx)?;
        Ok(Assembly::new(vec![], map!(ctx.code, |(_, x)| x), abi).emit())
    }

    fn infer(&self, ctx: &mut Context) -> Result<Type, CompileError> {
        macro_rules! query {
            ($bind: expr, $key: ident) => {
                match $bind {
                    Expr::$key(value) => Ok(value),
                    _ => Err(CompileError::Undefined(String::from(stringify!($key)))),
                }
            };
        }
        macro_rules! bind {
            ($name: expr, $typ: expr) => {{
                let id = ctx.local.var.len();
                ctx.local.var.push($typ.clone());
                ctx.local.scope.insert($name, ($typ, id));
            }};
        }
        match self {
            Expr::Integer(_) => Ok(Type::Integer),
            Expr::Float(_) => Ok(Type::Float),
            Expr::Add(n, m) => {
                let n = n.infer(ctx)?;
                let m = m.infer(ctx)?;
                n.equal(m, ctx.local)
            }
            Expr::Variable(name) => match ctx.var.get(name) {
                Some(typ) => Ok(typ.clone()),
                None => {
                    let typ = Type::Variable(ctx.idx);
                    ctx.var.insert(name.clone(), typ.clone());
                    ctx.idx += 1;
                    Ok(typ)
                }
            },
            Expr::Let(name, value, expr) => match *name.clone() {
                Expr::Variable(name) => transaction!(ctx.local.var, {
                    let typ = value.infer(ctx)?;
                    let id = ctx.local.var.len();
                    ctx.local.var.push(typ.clone());
                    ctx.local.scope.insert(name, (typ, id));
                    expr.infer(ctx)?
                }),
                Expr::Apply(name, args) => transaction!(ctx.local.var, {
                    let name = query!(*name, Variable)?;
                    let typ = transaction!(ctx.local, {
                        let ret = value.infer(ctx)?;
                        let args = remap!(args, |x| Ok(x.infer(ctx)?.unify(ctx)));
                        Type::Function(Box::new(ret), args)
                    })?;
                    ctx.local.scope.insert(name, typ.clone());
                    expr.infer(ctx)?
                }),
                _ => todo!(),
            },
            _ => todo!(),
        }
    }
}

impl Type {
    fn equal(&self, other: Type, ctx: &mut Lexical) -> Result<Type, CompileError> {
        match (self, &other) {
            (Type::Integer, Type::Integer) | (Type::Float, Type::Float) => Ok(other),
            (Type::Variable(n), Type::Variable(m)) if n == m => Ok(other),
            (Type::Variable(n), typ) | (typ, Type::Variable(n)) => {
                ctx.bind.insert(n.to_string(), typ.clone());
                Ok(typ.clone())
            }
            (n, m) => Err(CompileError::Mismatch(n.clone(), m.clone())),
        }
    }

    fn unify(&self, ctx: &mut Lexical) -> Type {
        let Type::Variable(name) = self else {
            return self.clone();
        };
        match ctx.bind.get(&name.to_string()) {
            Some(typ) => typ.clone(),
            _ => self.clone(),
        }
    }
}

impl Type {
    fn to_basic(&self) -> BasicType {
        match self {
            Type::Float => BasicType::Float,
            _ => BasicType::Integer,
        }
    }

    fn unify(&self, other: &Type) -> Result<Type, CompileError> {
        match (self, other) {
            (Type::Any, Type::Any) => Err(CompileError::Unknown(other.clone())),
            (Type::Any, typ) | (typ, Type::Any) => Ok(typ.clone()),
            (n, m) if n == m => Ok(n.clone()),
            (n, m) => Err(CompileError::Mismatch(n.clone(), m.clone())),
        }
    }

    fn mangle(&self) -> String {
        match (asm!("{:.1}", asm!("{self:?}")), self) {
            (marker, Type::Function(typ)) => marker + &typ.mangle(),
            (marker, Type::Class(name) | Type::Phantom(name)) => asm!("{marker}{name}"),
            (marker, Type::Array(typ, len)) => asm!("{marker}{len}") + &typ.mangle(),
            (marker, _) => marker,
        }
    }
}

impl PartialEq for Type {
    fn eq(&self, other: &Type) -> bool {
        match (self, other) {
            (Type::Integer, Type::Integer)
            | (Type::Bool, Type::Bool)
            | (Type::String, Type::String)
            | (Type::Float, Type::Float)
            | (Type::Phantom(_), Type::Phantom(_))
            | (Type::None, Type::None) => true,
            (Type::Any, _) | (_, Type::Any) => true,
            (Type::Class(n), Type::Class(m)) => n == m,
            (Type::Function(n), Type::Function(m)) => n == m,
            (Type::Array(n, i), Type::Array(m, j)) => n == m && i == j,
            _ => false,
        }
    }
}

#[macro_export]
macro_rules! transaction {
    ($ctx: expr, $inner_process: block) => {{
        let temp = $ctx.clone();
        let ret = (|| Ok::<_, CompileError>($inner_process))();
        $ctx = temp;
        ret
    }};
}
#[macro_export]
macro_rules! var {
    ($name: expr) => {{ ptr!(Expr::Variable(String::from($name))) }};
}

#[macro_export]
macro_rules! count {
    ($x: expr, $f: expr) => {{ iter!($x).enumerate().map($f).collect() }};
}
#[macro_export]
macro_rules! map {
    ($x: expr, $f: expr) => {{ iter!($x).map($f).collect::<Vec<_>>() }};
}
#[macro_export]
macro_rules! remap {
    ($x: expr, $f: expr) => {{ iter!($x).map($f).collect::<Result<Vec<_>, _>>()? }};
}
#[macro_export]
macro_rules! iter {
    ($x: expr) => {{ $x.clone().into_iter() }};
}

#[macro_export]
macro_rules! ptr {
    ($value: expr) => {{ Box::new($value.clone()) }};
}
#[macro_export]
macro_rules! void {
    ($value: expr) => {{
        $value;
    }};
}
