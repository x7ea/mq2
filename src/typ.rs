use crate::*;
type Err = CompileError;

impl Expr {
    pub fn compile(&self, abi: ABIConfig) -> Result<String, Err> {
        let mut ctx = Context::default();
        let entry_point = {
            let main = Expr::Apply(var!("main"), vec![]);
            Expr::Let(ptr!(main), ptr!(self), ptr!(main))
        };
        entry_point.infer(&mut ctx)?;
        Ok(Assembly::new(IndexSet::new(), map!(ctx.define, |(_, x)| x), abi).emit())
    }

    fn infer(&self, ctx: &mut Context) -> Result<(Type, IR), Err> {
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
                transaction!(ctx.local, {
                    for arg in &$args {
                        let name = arg.as_variable().ok_or(Err::Invalid)?;
                        let typ = Type::Variable(ctx.local.idx);
                        bind!(name.clone(), typ.clone());
                        ctx.local.idx += 1;
                    }
                    let (ret, ir) = $body.infer(ctx)?;
                    let var = {
                        let args = remap!($args, |x| x.infer(ctx));
                        map!(args, |(x, _)| x.unify(&mut ctx.local))
                    };
                    let func = {
                        let lower = |(id, typ): (usize, Type)| (id.to_string(), typ.lower());
                        Frame::new($name.clone(), var.len(), count!(ctx.local.var, lower), ir)
                    };
                    ctx.define.insert($name.clone(), func);
                    ret
                })
            }};
        }
        match self.clone() {
            Expr::Integer(i) => Ok((Type::Integer, IR::Integer(i))),
            Expr::Float(i) => Ok((Type::Float, IR::Float(i))),
            Expr::Add(n, m) => {
                let ((n, lhs), (m, rhs)) = (n.infer(ctx)?, m.infer(ctx)?);
                let typ = n.equal(m, &mut ctx.local)?;
                let val = (ptr!(lhs), ptr!(rhs));
                Ok((typ.clone(), IR::Add(typ.lower(), val)))
            }
            Expr::Variable(name) => match ctx.local.scope.get(&name) {
                Some((typ @ Type::Function(_, _, _), _)) => {
                    Ok((typ.clone(), IR::Load(name.to_string())))
                }
                Some((typ, id)) => Ok((typ.clone(), IR::Load(id.to_string()))),
                None => Err(Err::Undefined(name)),
            },
            Expr::Let(name, value, expr) => match *name.clone() {
                Expr::Variable(name) => transaction!(ctx.local.var, {
                    let (typ, ir) = value.infer(ctx)?;
                    block!(IR::Store(bind!(name, typ), ptr!(ir)), expr)
                }),
                Expr::Apply(name, args) => transaction!(ctx.local.var, {
                    let name = name.as_variable().ok_or(Err::Invalid)?;
                    let typ = transaction!(ctx.local, {
                        for arg in &args {
                            let name = arg.as_variable().ok_or(Err::Invalid)?;
                            let typ = Type::Variable(ctx.local.idx);
                            bind!(name.clone(), typ.clone());
                            ctx.local.idx += 1;
                        }
                        let (ret, ir) = value.infer(ctx)?;
                        let var = {
                            let args = remap!(args, |x| x.infer(ctx));
                            map!(args, |(x, _)| x.unify(&mut ctx.local))
                        };
                        let func = {
                            let lower = |(id, typ): (usize, Type)| (id.to_string(), typ.lower());
                            Frame::new(name.clone(), var.len(), count!(ctx.local.var, lower), ir)
                        };
                        ctx.define.insert(name.clone(), func);
                        ctx.template.insert(name.clone(), (args, *value));
                        Type::Function(name.clone(), Box::new(ret), var)
                    })?;
                    bind!(name.clone(), typ);
                    expr.infer(ctx)?
                }),
                _ => todo!(),
            },
            Expr::Apply(func, args) => {
                let (Type::Function(name, ret, params), func_ir) = func.infer(ctx)? else {
                    return Err(Err::Invalid);
                };
                let lower = |(t, x): (Type, IR)| (t.lower(), x.clone());
                let args: Vec<(Type, IR)> = remap!(args, |x| x.infer(ctx));
                let args_ir: Vec<(BasicType, IR)> = map!(args, lower);

                let check = |((n, _), m): ((Type, _), Type)| n.equal(m, &mut ctx.local).err();
                if let Some(err) = iter!(args).zip(params.clone()).find_map(check) {
                    return Err(err);
                }
                let generic_args = {
                    let args = iter!(params).filter(|typ| typ.is_variable());
                    map!(args, |x| x.unify(&mut ctx.local))
                };
                if generic_args.is_empty() {
                    Ok((*ret, IR::Call(ptr!(func_ir), args_ir)))
                } else {
                    let name = name.clone() + &map!(generic_args, |typ| asm!("_{typ:?}")).concat();
                    let (args, body) = ctx.template[&name].clone();
                    let _ret = mono!(name, args, body);
                    Ok((*ret, IR::Call(ptr!(IR::Load(name)), args_ir)))
                }
            }
        }
    }
}

impl Type {
    fn equal(&self, other: Type, ctx: &mut Lexical) -> Result<Type, Err> {
        match (self, &other) {
            (Type::Integer, Type::Integer) | (Type::Float, Type::Float) => Ok(other),
            (Type::Variable(n), Type::Variable(m)) if n == m => Ok(other),
            (Type::Variable(n), typ) | (typ, Type::Variable(n)) => {
                ctx.bind.insert(n.to_string(), typ.clone());
                Ok(typ.clone())
            }
            (n, m) => Err(Err::Mismatch(n.clone(), m.clone())),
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
    fn lower(&self) -> BasicType {
        match self {
            Type::Float => BasicType::Float,
            _ => BasicType::Integer,
        }
    }
}

#[macro_export]
macro_rules! transaction {
    ($ctx: expr, $inner_process: block) => {{
        let temp = $ctx.clone();
        let ret = (|| Ok::<_, Err>($inner_process))();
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
