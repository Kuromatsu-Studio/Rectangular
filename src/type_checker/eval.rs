use crate::{
    ast::{BinaryOp, UnaryOp},
    diagnostics::Span,
    hir::{ExprId, HIRExpr, HIRExprKind, HIRExprLiteral, HIRModule},
    resolver::{DefId, DefKind, Resolver},
    type_checker::{TypeChecker, types::TypeId},
};

#[derive(Clone, Hash, PartialEq, Eq)]
struct ComptimeInt(i128);

#[derive(Clone, Hash, PartialEq, Eq)]
pub enum Value {
    Int { value: ComptimeInt, ty: TypeId },
    Bool(bool),
    Lambda(ExprId),
    Type(TypeId),
    Runtime,
}

#[derive(Clone)]
pub enum EvalState {
    InProgress,
    Done(Value),
}

impl TypeChecker {
    pub fn eval(
        &mut self,
        module: &HIRModule,
        resolver: &Resolver,
        expr_id: ExprId,
    ) -> Option<Value> {
        let expr = &module.exprs[expr_id.0];
        let expr_ty = match self.expr_types[expr_id.0] {
            Some(ty) => ty,
            None => self.check_expr(module, resolver, expr_id, None),
        };

        match &expr.kind {
            HIRExprKind::Literal(lit) => match lit {
                HIRExprLiteral::INT(_)
                | HIRExprLiteral::I8(_)
                | HIRExprLiteral::U8(_)
                | HIRExprLiteral::I16(_)
                | HIRExprLiteral::U16(_)
                | HIRExprLiteral::I32(_)
                | HIRExprLiteral::U32(_)
                | HIRExprLiteral::I64(_)
                | HIRExprLiteral::U64(_)
                | HIRExprLiteral::USIZE(_)
                | HIRExprLiteral::ISIZE(_) => {
                    let val = self.int_lit_value(lit, expr.span.clone())?;
                    Some(Value::Int {
                        value: val,
                        ty: expr_ty,
                    })
                }
                HIRExprLiteral::Bool(v) => Some(Value::Bool(*v)),
                _ => None,
            },
            HIRExprKind::TypeValue(ty) => {
                Some(Value::Type(self.check_type_node(resolver, module, *ty)))
            }
            HIRExprKind::Identifier(_) => {
                let def_id = resolver.refs[expr_id.0]?;
                match resolver.definitions[def_id.0].kind {
                    DefKind::Param { lambda, index } => match self.frame.get(index) {
                        Some((owner, v)) if *owner == lambda => Some(v.clone()),
                        _ if self.frame.is_empty() => None,
                        _ => {
                            self.report_error(
                                "This parameter has no compile-time value here".to_string(),
                                None,
                                Some(expr.span.clone()),
                            );
                            None
                        }
                    },
                    DefKind::Let { .. } => self.eval_def(&def_id, module, resolver),
                }
            }
            HIRExprKind::Lambda { .. } => Some(Value::Lambda(expr_id)),
            HIRExprKind::Call { callee, args } => {
                let Value::Lambda(lambda_id) = self.eval(module, resolver, *callee)? else {
                    let ty = self.expr_types[callee.0].map(|t| self.type_name(t));
                    self.report_error(
                        format!(
                            "Cannot call a value of type '{}'",
                            ty.unwrap_or("unknown".to_string())
                        ),
                        None,
                        Some(module.exprs[callee.0].span.clone()),
                    );
                    return None;
                };

                let HIRExprKind::Lambda { params, body, .. } = &module.exprs[lambda_id.0].kind
                else {
                    self.report_ice(
                        "Function value doesn't point to a lambda".to_string(),
                        Some(expr.span.clone()),
                    );
                    return None;
                };

                if args.len() != params.len() {
                    let msg = format!(
                        "Expected {} argument(s) but got {}",
                        params.len(),
                        args.len()
                    );
                    self.report_error(msg, None, Some(expr.span.clone()));
                    return None;
                }

                let mut new_frame = Vec::new();
                for a in args.iter() {
                    new_frame.push((lambda_id, self.eval(module, resolver, *a)?));
                }

                if self.call_depth >= 100 {
                    self.report_error(
                        "Compile-time recursion is too deep".to_string(),
                        None,
                        Some(expr.span.clone()),
                    );
                    return None;
                }
                let old = std::mem::replace(&mut self.frame, new_frame);
                self.call_depth += 1;
                let result = self.eval(module, resolver, *body);
                self.call_depth -= 1;

                self.frame = old;
                result
            }
            HIRExprKind::Block(exprs) => match exprs.last() {
                Some(tail) => self.eval(module, resolver, *tail),
                None => None,
            },
            HIRExprKind::Binary { .. } => self.eval_binary(expr, module, resolver),
            HIRExprKind::Unary { op, operand } => {
                let val = self.eval(module, resolver, *operand)?;
                match (op, val) {
                    (UnaryOp::Neg, Value::Int { value, ty }) => Some(Value::Int {
                        value: ComptimeInt(-value.0),
                        ty,
                    }),
                    _ => {
                        self.report_error(
                            "Unsupported unary operator at comptime".to_string(),
                            None,
                            Some(expr.span.clone()),
                        );
                        None
                    }
                }
            }
            HIRExprKind::If {
                condition,
                if_body,
                else_body,
            } => {
                let Value::Bool(yes) = self.eval(module, resolver, *condition)? else {
                    return None;
                };

                if yes {
                    self.eval(module, resolver, *if_body)
                } else {
                    self.eval(module, resolver, (*else_body)?)
                }
            }
            _ => {
                self.report_error(
                    "Cannot support evaluation of this expression at comptime yet".to_string(),
                    None,
                    Some(expr.span.clone()),
                );
                None
            }
        }
    }

    pub fn eval_def(
        &mut self,
        def_id: &DefId,
        module: &HIRModule,
        resolver: &Resolver,
    ) -> Option<Value> {
        let key = (*def_id, self.frame.clone());
        match self.def_values.get(&key) {
            Some(e) => match e {
                EvalState::Done(v) => Some(v.clone()),
                EvalState::InProgress => {
                    self.report_error("This definition depends on itself".to_string(), None, None);
                    None
                }
            },
            None => {
                let DefKind::Let { id } = resolver.definitions[def_id.0].kind else {
                    return None;
                };
                let HIRExprKind::Let {
                    init: Some(init), ..
                } = module.exprs[id.0].kind
                else {
                    return None;
                };

                self.def_values.insert(key.clone(), EvalState::InProgress);
                match self.eval(module, resolver, init) {
                    Some(v) => {
                        self.def_values
                            .insert(key.clone(), EvalState::Done(v.clone()));
                        Some(v)
                    }
                    None => {
                        self.def_values.remove(&key);
                        None
                    }
                }
            }
        }
    }

    fn eval_binary(
        &mut self,
        expr: &HIRExpr,
        module: &HIRModule,
        resolver: &Resolver,
    ) -> Option<Value> {
        let HIRExprKind::Binary { op, lhs, rhs } = &expr.kind else {
            self.report_ice(
                "This function only handles binary ops".to_string(),
                Some(expr.span.clone()),
            );
            return None;
        };

        let l = self.eval(module, resolver, *lhs)?;
        let r = self.eval(module, resolver, *rhs)?;

        match (op, l, r) {
            (BinaryOp::Add, Value::Int { value: a, ty }, Value::Int { value: b, .. }) => {
                let val = a.0 + b.0;
                if !self.fits(val, ty) {
                    let ty_name = self.type_name(ty);
                    let msg = format!(
                        "Overflow: {} + {} is {}, which doesn't fit in '{}'",
                        a.0, b.0, val, ty_name
                    );
                    let hint = Some(format!(
                        "Type '{}' has a min value of '{}' and max value of '{}'",
                        ty_name,
                        self.min_of_type(ty),
                        self.max_of_type(ty)
                    ));
                    self.report_error(msg, hint, Some(expr.span.clone()));
                    return None;
                }
                Some(Value::Int {
                    value: ComptimeInt(val),
                    ty,
                })
            }
            (BinaryOp::Gt, Value::Int { value: a, .. }, Value::Int { value: b, .. }) => {
                Some(Value::Bool(a.0 > b.0))
            }
            (BinaryOp::Lt, Value::Int { value: a, .. }, Value::Int { value: b, .. }) => {
                Some(Value::Bool(a.0 < b.0))
            }
            (BinaryOp::Gte, Value::Int { value: a, .. }, Value::Int { value: b, .. }) => {
                Some(Value::Bool(a.0 >= b.0))
            }
            (BinaryOp::Lte, Value::Int { value: a, .. }, Value::Int { value: b, .. }) => {
                Some(Value::Bool(a.0 <= b.0))
            }
            _ => {
                self.report_error(
                    "Can't apply this binary operator at compile time yet".to_string(),
                    None,
                    Some(expr.span.clone()),
                );
                None
            }
        }
    }

    fn fits(&mut self, value: i128, ty: TypeId) -> bool {
        let max_val: i128 = self.max_of_type(ty);
        let min_val: i128 = self.min_of_type(ty);
        value >= min_val && value <= max_val
    }

    fn int_lit_value(&mut self, lit: &HIRExprLiteral, span: Span) -> Option<ComptimeInt> {
        let val = match lit {
            HIRExprLiteral::INT(v) => *v as i128,
            HIRExprLiteral::I8(v) => i128::from(*v),
            HIRExprLiteral::U8(v) => i128::from(*v),
            HIRExprLiteral::I16(v) => i128::from(*v),
            HIRExprLiteral::U16(v) => i128::from(*v),
            HIRExprLiteral::I32(v) => i128::from(*v),
            HIRExprLiteral::U32(v) => i128::from(*v),
            HIRExprLiteral::I64(v) => i128::from(*v),
            HIRExprLiteral::U64(v) => i128::from(*v),
            HIRExprLiteral::ISIZE(v) => *v as i128,
            HIRExprLiteral::USIZE(v) => *v as i128,
            _ => {
                self.report_ice("This isnt an integer literal".to_string(), Some(span));
                return None;
            }
        };
        Some(ComptimeInt(val))
    }
}
