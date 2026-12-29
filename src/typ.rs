use crate::*;

impl Expr {
    pub fn compile(&self, abi: ABIConfig) -> Result<String, CompileError> {
        let mut ctx = Context::default();
        let entry_point = {
            let main = Expr::Apply(var!("main"), vec![]);
            Expr::Let(ptr!(main), ptr!(self), ptr!(main))
        };
        entry_point.infer(&mut ctx)?;
        Ok(Assembly::new(IndexSet::new(), map!(ctx.define, |(_, x)| x), abi).emit())
    }

    fn infer(&self, ctx: &mut Context) -> Result<(Type, IR), CompileError> {
        macro_rules! bind {
            ($name: expr, $typ: expr) => {{
                let typ = $typ.clone();
                let id = ctx.local.var.len();
                ctx.local.var.push(typ.clone());
                ctx.local.scope.insert($name, (typ, id));
                id.to_string()
            }};
        }
        macro_rules! block {
            ($a: expr, $b: expr) => {{
                let (ret, b_ir) = $b.infer(ctx)?;
                (ret, IR::Block(vec![$a, b_ir]))
            }};
        }
        macro_rules! mono {
            ($name: expr, $args: expr, $body: expr) => {{
                let (ret, ir) = $body.infer(ctx)?;
                let args = remap!($args, |x| x.infer(ctx));
                let args = map!(args, |(x, _)| x.solve(&mut ctx.local));
                let func = {
                    let lower = |(id, typ): (usize, Type)| (id.to_string(), typ.lower());
                    Frame::new($name.clone(), args.len(), count!(ctx.local.var, lower), ir)
                };
                if filter!(args, Type::is_variable).is_empty() {
                    ctx.define.insert($name.clone(), func);
                }
                ctx.template.insert($name.clone(), ($args, $body));
                Type::Function($name.clone(), Box::new(ret), args)
            }};
        }
        match self.clone() {
            Expr::Integer(i) => Ok((Type::Integer, IR::Integer(i))),
            Expr::Float(i) => Ok((Type::Float, IR::Float(i))),
            Expr::String(i) => Ok((Type::String, IR::String(i))),
            Expr::Add(n, m) => {
                let (n, lhs) = n.infer(ctx)?;
                let (m, rhs) = m.infer(ctx)?;
                let typ = n.unify(m, &mut ctx.local)?;
                Ok((typ.clone(), IR::Add(typ.lower(), (ptr!(lhs), ptr!(rhs)))))
            }
            Expr::Variable(name) => match (ctx.local.scope.get(&name), ctx.local.lib.get(&name)) {
                (None, Some(typ @ Type::Function(_, _, _))) => Ok((typ.clone(), IR::Load(name))),
                (None, Some(typ @ Type::Symbol(_))) => Ok((typ.clone(), IR::Load(name))),
                (Some((typ, id)), None) => Ok((typ.clone(), IR::Load(id.to_string()))),
                _ => Err(CompileError::Undefined(name)),
            },
            Expr::Let(name, value, expr) => match *name.clone() {
                Expr::Variable(name) => transaction!(ctx.local.scope, {
                    let (typ, ir) = value.infer(ctx)?;
                    let stackframe_offset = bind!(name, typ);
                    block!(IR::Store(stackframe_offset, ptr!(ir)), expr)
                }),
                Expr::Apply(name, args) => transaction!(ctx.local.scope, {
                    let name = name.as_variable().ok_or(CompileError::Invalid)?;
                    let typ = transaction!(ctx.local, {
                        (ctx.local.var.clear(), ctx.local.scope.clear());
                        for arg in &args {
                            let name = arg.as_variable().ok_or(CompileError::Invalid)?;
                            let typ = Type::Variable(ctx.local.idx);
                            bind!(name.clone(), typ.clone());
                            ctx.local.idx += 1;
                        }
                        mono!(name, args, *value)
                    })?;
                    println!("{typ:?}");
                    ctx.local.lib.insert(name.clone(), typ);
                    expr.infer(ctx)?
                }),
                Expr::String(name) => transaction!(ctx.local.lib, {
                    let (typ, _) = value.infer(ctx)?;
                    ctx.extrn.insert(name.clone());
                    ctx.local.lib.insert(name, Type::Symbol(ptr!(typ)));
                    expr.infer(ctx)?
                }),
                _ => todo!(),
            },
            Expr::Apply(func, args) => {
                let (typ, func_ir) = func.infer(ctx)?;
                let args: Vec<(Type, IR)> = remap!(args, |x| x.infer(ctx));
                let args_ir = map!(args, |(typ, id)| (typ.lower(), id.clone()));
                let expect = typ.unify(Type::Callable(map!(args, |(x, _)| x)), &mut ctx.local)?;
                if let Type::Symbol(ret) = expect {
                    return Ok((*ret.clone(), IR::Call(ptr!(func_ir), args_ir)));
                };
                let Type::Function(name, ret, param) = expect else {
                    return Err(CompileError::Solve(typ));
                };
                let generic = {
                    let check = |x: Type| x.solve(&mut ctx.local);
                    map!(filter!(param, Type::is_variable), check)
                };
                if generic.is_empty() {
                    return Ok((*ret.clone(), IR::Call(ptr!(func_ir), args_ir)));
                }
                let (params, body) = ctx.template[name].clone();
                let name = asm!("{name}_{}", map!(generic, |typ| typ.mangle()).concat());
                let typ = transaction!(ctx.local, {
                    (ctx.local.var.clear(), ctx.local.scope.clear());
                    for (name, (typ, _)) in zip!(params, args) {
                        let name = name.as_variable().ok_or(CompileError::Invalid)?;
                        bind!(name.clone(), typ.clone());
                    }
                    mono!(name, params, body)
                })?;
                println!("{typ:?}");
                let (_, ret, _) = typ.as_function().ok_or(CompileError::Invalid)?;
                let ir = IR::Call(ptr!(IR::Load(name)), args_ir);
                Ok((*ret.clone(), ir))
            }
            Expr::Kind(typ) => Ok((typ.clone(), IR::Null)),
        }
    }
}

impl Type {
    fn unify(&self, other: Type, ctx: &mut Lexical) -> Result<Type, CompileError> {
        match (self, &other) {
            (Type::Integer, Type::Integer) | (Type::Float, Type::Float) => Ok(other),
            (typ @ Type::Symbol(_), Type::Callable(_))
            | (Type::Callable(_), typ @ Type::Symbol(_)) => Ok(typ.clone()),
            (typ @ Type::Function(_, _, param), Type::Callable(args))
            | (Type::Callable(args), typ @ Type::Function(_, _, param)) => {
                if param.len() != args.len() {
                    return Err(CompileError::Shortage(param.len(), args.len()));
                }
                zip!(args, param)
                    .find_map(|(n, m)| n.unify(m, ctx).err())
                    .map_or(Ok(()), Err)?;
                Ok(typ.clone())
            }
            (Type::Variable(n), Type::Variable(m)) if n == m => Ok(other),
            (Type::Variable(n), Type::Variable(_)) => {
                ctx.bind.insert(n.to_string(), other.clone());
                Ok(other.clone())
            }
            (Type::Variable(n), typ) | (typ, Type::Variable(n)) => {
                ctx.bind.insert(n.to_string(), typ.clone());
                Ok(typ.clone())
            }
            (n, m) => Err(CompileError::Mismatch(n.clone(), m.clone())),
        }
    }

    fn solve(&self, ctx: &mut Lexical) -> Type {
        let Type::Variable(name) = self else {
            return self.clone();
        };
        match ctx.bind.get(&name.to_string()).cloned() {
            Some(typ) => typ.solve(ctx),
            _ => self.clone(),
        }
    }

    fn lower(&self) -> BasicType {
        match self {
            Type::Float => BasicType::Float,
            _ => BasicType::Integer,
        }
    }

    fn mangle(&self) -> String {
        match self {
            Type::Variable(i) => i.to_string(),
            Type::Function(sig, _, _) => sig.clone(),
            _ => asm!("{:.1}", asm!("{self:?}").to_lowercase()),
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
macro_rules! filter {
    ($x: expr, $f: expr) => {{ iter!($x).filter($f).collect::<Vec<_>>() }};
}
#[macro_export]
macro_rules! iter {
    ($x: expr) => {{ $x.clone().into_iter() }};
}
#[macro_export]
macro_rules! zip {
    ($x: expr, $y: expr) => {{ iter!($x).zip($y.clone()) }};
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
