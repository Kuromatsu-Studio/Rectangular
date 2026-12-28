use crate::{
    ast::UnaryOp,
    hir::{ExprId, HIRExprKind, HIRExprLiteral, HIRModule, HIRParam, TypeNodeId},
    resolver::{DefKind, Resolver},
    type_checker::{
        TypeChecker,
        eval::Value,
        types::{
            Type::{self, TYPE},
            TypeId,
        },
    },
};

impl TypeChecker {
    pub fn check_expr(
        &mut self,
        module: &HIRModule,
        resolver: &Resolver,
        expr_id: ExprId,
        expected_type: Option<TypeId>,
    ) -> TypeId {
        if let Some(done) = self.expr_types[expr_id.0] {
            return done;
        }
        let expr = &module.exprs[expr_id.0];

        if self.in_progress[expr_id.0] {
            self.report_error(
                "Cycle while computing the type of this expression".to_string(),
                Some(
                    "this declaration depends on itself, directly or through other declarations"
                        .to_string(),
                ),
                Some(expr.span.clone()),
            );
            return self.intern(Type::Error);
        }
        self.in_progress[expr_id.0] = true;

        let ty_id = match &expr.kind {
            HIRExprKind::Literal(lit) => self.expr_lit_type_id(lit, expected_type),
            HIRExprKind::Let {
                name,
                ty: annotation,
                init,
                ..
            } => {
                let annotated =
                    annotation.map(|ty_id| self.check_type_node(resolver, module, ty_id));
                if let Some(init_id) = init {
                    if let HIRExprKind::Lambda { params, ret, .. } = &module.exprs[init_id.0].kind {
                        if annotated.is_none() {
                            let (sig, _) = self.lambda_signature(resolver, module, params, ret);
                            self.expr_types[expr_id.0] = Some(sig);
                        }
                    }
                }
                if let Some(a) = annotated {
                    self.expr_types[expr_id.0] = Some(a);
                }

                let init_ty = init.map(|init_id| {
                    (
                        init_id,
                        self.check_expr(module, resolver, init_id, annotated),
                    )
                });

                if let Some(init_id) = init {
                    if let HIRExprKind::TypeValue(ty) = &module.exprs[init_id.0].kind {
                        let key = (*ty, self.frame.clone());
                        if let Some(&sid) = self.mapped_structs.get(&key) {
                            self.struct_infos[sid.0]
                                .name
                                .get_or_insert_with(|| name.clone());
                        }
                    }
                }

                match (annotated, init_ty) {
                    (Some(a), Some((i, t))) => {
                        if !self.is_compatible(a, t) {
                            let span = Some(module.exprs[i.0].span.clone());
                            let expected_name = self.type_name(a);
                            let actual_name = self.type_name(t);
                            let hint = Some(format!(
                                "The annotated type '{}' doesnt match the initializer type '{}' try casting or changing the type annotation on the let expression",
                                expected_name, actual_name
                            ));
                            self.type_mismatch_error(expected_name, actual_name, hint, span);
                        }
                        a
                    }
                    (Some(a), None) => a,
                    (None, Some((_, t))) => t,
                    (None, None) => {
                        self.report_ice("The parser should have blocked lets that lack both an annotation and an instantiation".to_string(),
                            Some(expr.span.clone()));
                        self.intern(Type::Error)
                    }
                }
            }
            HIRExprKind::Lambda { params, ret, body } => {
                let (fn_ty, ret_ty) = self.lambda_signature(resolver, module, params, ret);

                self.return_type_stack.push(ret_ty);
                let body_id = self.check_expr(module, resolver, *body, Some(ret_ty));
                if !self.is_compatible(ret_ty, body_id) {
                    let ret_name = self.type_name(ret_ty);
                    let body_ret_name = self.type_name(body_id);
                    let msg = format!(
                        "Lambda was annotated with return type of '{}' but got a return type of '{}'",
                        ret_name, body_ret_name
                    );
                    self.report_error(msg, None, Some(module.exprs[body.0].span.clone()));
                }
                self.return_type_stack.pop();

                fn_ty
            }
            HIRExprKind::Constructor { members, name } => {
                let ty = match name {
                    Some(name) => resolver.refs[name.0]
                        .and_then(|def_id| self.type_of_def(module, resolver, def_id)),
                    None => expected_type,
                };

                if let Some(t) = ty {
                    if matches!(self.lookup(t), Type::Error) {
                        return t;
                    }
                }

                let Some((ty, Type::Struct(struct_id))) = ty.map(|t| (t, self.lookup(t))) else {
                    self.report_error(
                        "Cannot tell which struct this constructs".to_string(),
                        None,
                        Some(expr.span.clone()),
                    );
                    return self.intern(Type::Error);
                };

                let info = self.struct_infos[struct_id.0].clone();
                let mut seen = vec![false; info.members.len()];

                for arg in members.iter() {
                    let span = arg.span.clone();
                    let Some(i) = info.members.iter().position(|m| m.0 == arg.name) else {
                        self.report_error(
                            format!("No member named '{}'", arg.name),
                            None,
                            Some(span),
                        );
                        continue;
                    };
                    if seen[i] {
                        self.report_error(
                            format!("'{}' is given twice", arg.name),
                            None,
                            Some(span.clone()),
                        );
                    }
                    seen[i] = true;

                    let want = info.members[i].1;
                    let got = self.check_expr(module, resolver, arg.val, Some(want));
                    if !self.is_compatible(want, got) {
                        let (w, g) = (self.type_name(want), self.type_name(got));
                        self.type_mismatch_error(w, g, None, Some(span));
                    }
                }

                for (member, given) in info.members.iter().zip(seen) {
                    if !given {
                        self.report_error(
                            format!("Missing member '{}'", member.0),
                            None,
                            Some(expr.span.clone()),
                        );
                    }
                }
                ty
            }
            HIRExprKind::Block(exprs) => match exprs.split_last() {
                None => self.intern(Type::U0),
                Some((last, rest)) => {
                    for e in rest {
                        self.check_expr(module, resolver, *e, None);
                    }
                    self.check_expr(module, resolver, *last, expected_type)
                }
            },
            HIRExprKind::Call { callee, args } => {
                let callee_expr = &module.exprs[callee.0];
                let callee_ty = self.check_expr(module, resolver, *callee, None);

                if self.is_error(callee_ty) {
                    for arg in args {
                        self.check_expr(module, resolver, *arg, None);
                    }
                    return self.intern(Type::Error);
                }

                let sig = match &self.types[callee_ty.0] {
                    Type::Lambda { params, ret } => Some((params.clone(), *ret)),
                    _ => None,
                };

                match sig {
                    Some((params, ret)) => {
                        let type_ty = self.intern(Type::TYPE);

                        if params.contains(&type_ty) && ret != type_ty {
                            let Some(Value::Lambda(lambda_expr)) =
                                self.eval(module, resolver, *callee)
                            else {
                                self.report_error(
                                    "Non callable".to_string(),
                                    None,
                                    Some(expr.span.clone()),
                                );
                                return self.intern(Type::Error);
                            };

                            let HIRExprKind::Lambda {
                                params: nodes,
                                ret: ret_node,
                                ..
                            } = &module.exprs[lambda_expr.0].kind
                            else {
                                return self.intern(Type::Error);
                            };

                            let mut new_frame = Vec::new();
                            for (param, arg) in nodes.iter().zip(args.iter()) {
                                let old = std::mem::replace(&mut self.frame, new_frame.clone());
                                let want = self.check_type_node(resolver, module, param.ty);
                                self.frame = old;

                                let got = self.check_expr(module, resolver, *arg, Some(want));
                                if !self.is_compatible(want, got) {
                                    let (w, g) = (self.type_name(want), self.type_name(got));
                                    self.type_mismatch_error(
                                        w,
                                        g,
                                        None,
                                        Some(module.exprs[arg.0].span.clone()),
                                    );
                                }

                                let val = if want == type_ty {
                                    match self.eval(module, resolver, *arg) {
                                        Some(v) => v,
                                        None => return self.intern(Type::Error),
                                    }
                                } else {
                                    Value::Runtime
                                };
                                new_frame.push((lambda_expr, val));
                            }

                            let old = std::mem::replace(&mut self.frame, new_frame);
                            let result = self.check_type_node(resolver, module, *ret_node);
                            self.frame = old;
                            return result;
                        }

                        if params.len() != args.len() {
                            self.report_error(
                                format!(
                                    "Expected '{}' argument(s) but got '{}'",
                                    params.len(),
                                    args.len()
                                ),
                                Some("Please ensure that the number of arguments match the number of parameters the lambda was declared with".to_string()),
                                Some(expr.span.clone()),
                            );
                        }

                        for (i, (arg, param_ty)) in args.iter().zip(params.iter()).enumerate() {
                            let arg_ty = self.check_expr(module, resolver, *arg, Some(*param_ty));
                            if !self.is_compatible(*param_ty, arg_ty) {
                                let param_ty_name = self.type_name(*param_ty);
                                let arg_ty_name = self.type_name(arg_ty);
                                let arg_num = i + 1;
                                let msg = format!(
                                    "Argument '{}' expected type '{}' but got '{}'",
                                    arg_num, param_ty_name, arg_ty_name
                                );
                                self.report_error(
                                    msg,
                                    None,
                                    Some(module.exprs[arg.0].span.clone()),
                                );
                            }
                        }

                        ret
                    }
                    None => {
                        let ty_name = self.type_name(callee_ty);
                        let msg = format!("Value of type '{}' is not callable", ty_name);
                        let hint = Some(
                            "Only lambda types for example 'fn(): u0' are callable".to_string(),
                        );
                        self.report_error(msg, hint, Some(callee_expr.span.clone()));

                        self.intern(Type::Error)
                    }
                }
            }
            HIRExprKind::Identifier(_) => {
                let Some(def_id) = &resolver.refs[expr_id.0] else {
                    self.report_ice(
                        "The name resolver should have caught missing definitions".to_string(),
                        Some(expr.span.clone()),
                    );
                    return self.intern(Type::Error);
                };

                match &resolver.definitions[def_id.0].kind {
                    DefKind::Let { id } => self.check_expr(module, resolver, *id, None),
                    DefKind::Param { lambda, index } => {
                        let parent_expr = &module.exprs[lambda.0];
                        match &parent_expr.kind {
                            HIRExprKind::Lambda { params, .. } => {
                                let param = &params[*index];
                                self.check_type_node(resolver, module, param.ty)
                            }
                            _ => {
                                self.report_ice(
                                    "Params should only be tied to lambdas".to_string(),
                                    Some(parent_expr.span.clone()),
                                );
                                self.intern(Type::Error)
                            }
                        }
                    }
                }
            }
            HIRExprKind::Binary { op, lhs, rhs, .. } => self.binary_op_ty(
                module,
                resolver,
                op,
                *lhs,
                *rhs,
                expected_type,
                Some(expr.span.clone()),
            ),
            HIRExprKind::Unary { op, operand } => {
                let hint = match op {
                    UnaryOp::Not => Some(self.intern(Type::Bool)),
                    _ => expected_type,
                };
                let operand_ty = self.check_expr(module, resolver, *operand, hint);
                if self.is_error(operand_ty) {
                    self.intern(Type::Error)
                } else {
                    match op {
                        UnaryOp::Neg => {
                            if !self.is_signed(operand_ty) {
                                let ty_name = self.type_name(operand_ty);
                                let msg = format!(
                                    "unary operator '{}' cannot be applied to unsigned type '{}'",
                                    op, ty_name
                                );
                                let err_hint= Some("unsigned types cant be negated, please consider converting to a signed type first".to_string());
                                self.report_error(msg, err_hint, Some(expr.span.clone()));
                                self.intern(Type::Error)
                            } else {
                                operand_ty
                            }
                        }
                        UnaryOp::Not => {
                            if !matches!(self.types[operand_ty.0], Type::Bool) {
                                let ty_name = self.type_name(operand_ty);
                                let msg = format!(
                                    "operator '{}' cannot be applied to type '{}'",
                                    op, ty_name
                                );
                                let err_hint = Some("! works on the bool type only try ~ for a bitwise not on integer types".to_string());
                                self.report_error(msg, err_hint, Some(expr.span.clone()));
                                self.intern(Type::Bool)
                            } else {
                                operand_ty
                            }
                        }
                        UnaryOp::BitNot => {
                            if !self.is_integer(operand_ty) {
                                let ty_name = self.type_name(operand_ty);
                                let msg = format!(
                                    "operator '{}' cannot be applied to type '{}'",
                                    op, ty_name
                                );
                                let err_hint = Some("~ only works on integer types".to_string());
                                self.report_error(msg, err_hint, Some(expr.span.clone()));
                                self.intern(Type::Error)
                            } else {
                                operand_ty
                            }
                        }
                        UnaryOp::Invalid => {
                            self.report_ice(
                                "The parser and hir should have caught this".to_string(),
                                Some(expr.span.clone()),
                            );
                            self.intern(Type::Error)
                        }
                    }
                }
            }
            HIRExprKind::If {
                condition,
                if_body,
                else_body,
            } => {
                let bool_ty = self.intern(Type::Bool);
                let cond_ty = self.check_expr(module, resolver, *condition, Some(bool_ty));
                if !self.is_compatible(bool_ty, cond_ty) {
                    let cond_ty_name = self.type_name(cond_ty);
                    let msg = format!("Expected 'bool' but got '{}'", cond_ty_name);
                    let hint = Some(
                        "An if expression's condition must always be of type 'bool'".to_string(),
                    );
                    self.report_error(msg, hint, Some(module.exprs[condition.0].span.clone()));
                }

                let if_hint = if else_body.is_some() {
                    expected_type
                } else {
                    None
                };

                let if_body_ty = self.check_expr(module, resolver, *if_body, if_hint);
                match else_body {
                    Some(else_body) => {
                        let usable = !self.is_error(if_body_ty) && !self.is_noreturn(if_body_ty);
                        let ty_hint =
                            expected_type.or(if usable { Some(if_body_ty) } else { None });
                        let else_ty = self.check_expr(module, resolver, *else_body, ty_hint);

                        if !self.is_compatible(if_body_ty, else_ty) {
                            let (l, r) = (self.type_name(if_body_ty), self.type_name(else_ty));
                            let msg = format!(
                                "if path evaluates to type '{}' and else path evaluates to type '{}'",
                                l, r
                            );
                            let hint = Some(
                                "The if and else paths of an if expression must have the same type"
                                    .to_string(),
                            );
                            self.report_error(
                                msg,
                                hint,
                                Some(module.exprs[else_body.0].span.clone()),
                            );
                        }

                        if self.is_error(if_body_ty) || self.is_noreturn(if_body_ty) {
                            else_ty
                        } else {
                            if_body_ty
                        }
                    }

                    None => self.intern(Type::U0),
                }
            }
            HIRExprKind::While { condition, body } => {
                let bool_ty = self.intern(Type::Bool);
                let cond_ty = self.check_expr(module, resolver, *condition, Some(bool_ty));
                if !self.is_compatible(bool_ty, cond_ty) {
                    let cond_ty_name = self.type_name(cond_ty);
                    let msg = format!("Expected 'bool' but got '{}'", cond_ty_name);
                    let hint = Some(
                        "A while expression's condition must always be of type 'bool'".to_string(),
                    );
                    self.report_error(msg, hint, Some(module.exprs[condition.0].span.clone()));
                }

                let _ = self.check_expr(module, resolver, *body, None);
                self.intern(Type::U0)
            }
            HIRExprKind::Return(inner) => {
                let current = self.return_type_stack.last().copied();
                match current {
                    Some(ret_t) => match inner {
                        Some(inexp) => {
                            let expr_ty = self.check_expr(module, resolver, *inexp, Some(ret_t));
                            if !self.is_compatible(ret_t, expr_ty) {
                                let (e, a) = (self.type_name(ret_t), self.type_name(expr_ty));
                                self.type_mismatch_error(
                                    e,
                                    a,
                                    None,
                                    Some(module.exprs[inexp.0].span.clone()),
                                );
                            }
                        }
                        None => {
                            let u0_ty = self.intern(Type::U0);
                            if !self.is_compatible(u0_ty, ret_t) {
                                let e = self.type_name(ret_t);
                                let msg =
                                    format!("this lambda returns '{}' but return has no value", e);
                                let hint = Some("Please give return a value, or change the return type annotation to 'u0'".to_string());
                                self.report_error(msg, hint, Some(expr.span.clone()));
                            }
                        }
                    },
                    None => (), //Ignore for now
                }

                self.intern(Type::Noreturn)
            }
            HIRExprKind::Break | HIRExprKind::Continue => self.intern(Type::Noreturn),
            HIRExprKind::Defer(inner) => {
                let inner_ty = self.check_expr(module, resolver, *inner, expected_type);
                let u0_ty = self.intern(Type::U0);
                if !self.is_compatible(u0_ty, inner_ty) {
                    let u0_name = self.type_name(u0_ty);
                    let inner_name = self.type_name(inner_ty);
                    let hint= Some("The nested expressions for a defer must always be of type 'u0' try wrapping the expression in a block that discards the value or use an expression of type 'u0'".to_string());
                    self.type_mismatch_error(
                        u0_name,
                        inner_name,
                        hint,
                        Some(module.exprs[inner.0].span.clone()),
                    );
                }
                self.intern(Type::U0)
            }
            HIRExprKind::TypeValue(ty) => {
                self.check_type_node(resolver, module, *ty);
                self.intern(Type::TYPE)
            }
            _ => todo!("Support more expressions"),
        };

        self.in_progress[expr_id.0] = false; //Completed
        self.expr_types[expr_id.0] = Some(ty_id);
        ty_id
    }

    fn lambda_signature(
        &mut self,
        resolver: &Resolver,
        module: &HIRModule,
        params: &[HIRParam],
        ret: &TypeNodeId,
    ) -> (TypeId, TypeId) {
        let param_tys: Vec<TypeId> = params
            .iter()
            .map(|p| self.check_type_node(resolver, module, p.ty))
            .collect();

        let ret_ty_id = self.check_type_node(resolver, module, *ret);

        (
            self.intern(Type::Lambda {
                params: param_tys,
                ret: ret_ty_id,
            }),
            ret_ty_id,
        )
    }

    fn expr_lit_type_id(&mut self, lit: &HIRExprLiteral, expected: Option<TypeId>) -> TypeId {
        if let HIRExprLiteral::INT(_) = lit {
            return match expected {
                Some(t) if self.is_integer(t) => t,
                _ => self.intern(Type::ISIZE),
            };
        } else if let HIRExprLiteral::FLT(_) = lit {
            return match expected {
                Some(t) if self.is_float(t) => t,
                _ => self.intern(Type::F64),
            };
        }

        let ty = match lit {
            HIRExprLiteral::I8(_) => Type::I8,
            HIRExprLiteral::U8(_) => Type::U8,
            HIRExprLiteral::I16(_) => Type::I16,
            HIRExprLiteral::U16(_) => Type::U16,
            HIRExprLiteral::I32(_) => Type::I32,
            HIRExprLiteral::U32(_) => Type::U32,
            HIRExprLiteral::U64(_) => Type::U64,
            HIRExprLiteral::I64(_) => Type::I64,
            HIRExprLiteral::USIZE(_) => Type::USIZE,
            HIRExprLiteral::ISIZE(_) => Type::ISIZE,
            HIRExprLiteral::Bool(_) => Type::Bool,
            HIRExprLiteral::F32(_) => Type::F32,
            HIRExprLiteral::F64(_) => Type::F64,
            HIRExprLiteral::Char8(_) => Type::C8,
            HIRExprLiteral::Char16(_) => Type::C16,
            HIRExprLiteral::Char32(_) => Type::C32,
            _ => todo!("Support all literals"),
        };
        let ty_id = self.intern(ty);
        ty_id
    }
}
