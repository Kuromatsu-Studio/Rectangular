use crate::{
    ast::{BinaryOp, UnaryOp},
    diagnostics::Span,
    hir::{ExprId, HIRExprKind, HIRExprLiteral, HIRModule, HIRParam, TypeNodeId},
    resolver::{DefKind, Resolver},
    type_checker::{
        core::TypeChecker,
        types::{Type, TypeId},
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
                ty: annotation,
                init,
                ..
            } => {
                let annotated = annotation.map(|ty_id| self.check_type_node(module, ty_id));
                if let Some(init_id) = init {
                    if let HIRExprKind::Lambda { params, ret, .. } = &module.exprs[init_id.0].kind {
                        if annotated.is_none() {
                            let (sig, _) = self.lambda_signature(module, params, ret);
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

                match (annotated, init_ty) {
                    (Some(a), Some((i, t))) => {
                        if !self.is_compatible(a, t) {
                            let span = Some(module.exprs[i.0].span.clone());
                            let expected_name = self.type_name(a);
                            let actual_name = self.type_name(t);
                            self.type_mismatch_error(expected_name, actual_name, span);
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
                let (fn_ty, ret_ty) = self.lambda_signature(module, params, ret);

                let body_id = self.check_expr(module, resolver, *body, Some(ret_ty));
                if !self.is_compatible(ret_ty, body_id) {
                    let ret_name = self.type_name(ret_ty);
                    let body_ret_name = self.type_name(body_id);
                    let msg = format!(
                        "Lambda was annotated with return type of '{}' but got a return type of '{}'",
                        ret_name, body_ret_name
                    );
                    self.report_error(msg, None, Some(expr.span.clone()));
                }

                fn_ty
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
                                self.check_type_node(module, param.ty)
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
            HIRExprKind::Binary { op, lhs, rhs, .. } => match op {
                BinaryOp::Add
                | BinaryOp::Minus
                | BinaryOp::Mul
                | BinaryOp::Div
                | BinaryOp::Modulus => {
                    let (l, r) = self.check_operands(module, resolver, *lhs, *rhs, expected_type);
                    self.arithmetic_type_id(op, l, r, Some(expr.span.clone()))
                }
                BinaryOp::Eq
                | BinaryOp::Neq
                | BinaryOp::Gt
                | BinaryOp::Lt
                | BinaryOp::Gte
                | BinaryOp::Lte => {
                    let (l, r) = self.check_operands(module, resolver, *lhs, *rhs, None);
                    self.comparison_type_id(op, l, r, Some(expr.span.clone()))
                }
                BinaryOp::AddAssign
                | BinaryOp::SubAssign
                | BinaryOp::MulAssign
                | BinaryOp::DivAssign => {
                    let left_ty_id = self.check_expr(module, resolver, *lhs, None);
                    let right_ty_id = self.check_expr(module, resolver, *rhs, Some(left_ty_id));

                    self.compound_assign_type_id(
                        op,
                        left_ty_id,
                        right_ty_id,
                        Some(expr.span.clone()),
                    );
                    self.intern(Type::U0)
                }
                BinaryOp::LogicalOr | BinaryOp::LogicalAnd => {
                    let bool_ty_id = self.intern(Type::Bool);
                    let left_ty_id = self.check_expr(module, resolver, *lhs, Some(bool_ty_id));
                    let right_ty_id = self.check_expr(module, resolver, *rhs, Some(bool_ty_id));

                    self.logical_type_id(op, left_ty_id, right_ty_id, Some(expr.span.clone()))
                }

                BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor => {
                    let (l, r) = self.check_operands(module, resolver, *lhs, *rhs, expected_type);

                    self.bitwise_type_id(op, l, r, Some(expr.span.clone()))
                }

                BinaryOp::Shr | BinaryOp::Shl => {
                    let left_ty_id = self.check_expr(module, resolver, *lhs, expected_type);
                    let right_ty_id = self.check_expr(module, resolver, *rhs, None);

                    self.shift_type_id(op, left_ty_id, right_ty_id, Some(expr.span.clone()))
                }
                BinaryOp::Assign => {
                    let left_ty_id = self.check_expr(module, resolver, *lhs, None);
                    let right_ty_id = self.check_expr(module, resolver, *rhs, Some(left_ty_id));

                    self.assign_ty_id(left_ty_id, right_ty_id, Some(expr.span.clone()))
                }
                _ => todo!("Support more binary operators"),
            },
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
            _ => todo!("Support more expressions"),
        };

        self.in_progress[expr_id.0] = false; //Completed
        self.expr_types[expr_id.0] = Some(ty_id);
        ty_id
    }

    fn lambda_signature(
        &mut self,
        module: &HIRModule,
        params: &[HIRParam],
        ret: &TypeNodeId,
    ) -> (TypeId, TypeId) {
        let param_tys: Vec<TypeId> = params
            .iter()
            .map(|p| self.check_type_node(module, p.ty))
            .collect();

        let ret_ty_id = self.check_type_node(module, *ret);

        (
            self.intern(Type::Lambda {
                params: param_tys,
                ret: ret_ty_id,
            }),
            ret_ty_id,
        )
    }

    fn compound_assign_type_id(
        &mut self,
        op: &BinaryOp,
        lhs: TypeId,
        rhs: TypeId,
        span: Option<Span>,
    ) -> TypeId {
        match op {
            BinaryOp::AddAssign
            | BinaryOp::SubAssign
            | BinaryOp::MulAssign
            | BinaryOp::DivAssign => {
                let _ = self.arithmetic_type_id(op, lhs, rhs, span);
            }
            // BinaryOp::BitAndAssign | BinaryOp::BitOrAssign | BinaryOp::BitXorAssign => {
            //     let _ = self.bitwise_type_id(op, lhs, rhs, span);
            // }
            // BinaryOp::ShlAssign | BinaryOp::ShrAssign => {
            //     let _ = self.shift_type_id(op, lhs, rhs, span);
            // }
            _ => {}
        }
        self.intern(Type::U0)
    }

    fn assign_ty_id(&mut self, lhs: TypeId, rhs: TypeId, span: Option<Span>) -> TypeId {
        if self.is_error(lhs) || self.is_error(rhs) {
            return self.intern(Type::Error);
        }

        if !self.is_compatible(lhs, rhs) {
            let expected_name = self.type_name(lhs);
            let actual_name = self.type_name(rhs);
            self.type_mismatch_error(expected_name, actual_name, span);
            return self.intern(Type::U0);
        }

        self.intern(Type::U0)
    }

    fn shift_type_id(
        &mut self,
        op: &BinaryOp,
        lhs: TypeId,
        rhs: TypeId,
        span: Option<Span>,
    ) -> TypeId {
        if self.is_error(lhs) || self.is_error(rhs) {
            return self.intern(Type::Error);
        }
        if !self.is_integer(lhs) || !self.is_integer(rhs) {
            let lhs_name = self.type_name(lhs);
            let rhs_name = self.type_name(rhs);
            let msg = format!(
                "operator '{}' cannot be applied to types '{}' and '{}' ",
                op, lhs_name, rhs_name
            );
            self.report_error(
                msg,
                Some("shifts need integer operands on both sides".to_string()),
                span,
            );
            return self.intern(Type::Error);
        }
        lhs
    }

    fn bitwise_type_id(
        &mut self,
        op: &BinaryOp,
        lhs: TypeId,
        rhs: TypeId,
        span: Option<Span>,
    ) -> TypeId {
        let Some(ty) = self.same_type(lhs, rhs, span.clone()) else {
            return self.intern(Type::Error);
        };

        if !self.is_integer(ty) {
            let lhs_name = self.type_name(lhs);
            self.report_error(
                format!(
                    "operator '{}' cannot be applied to operands of type '{}'",
                    op, lhs_name
                ),Some("bitwise operators work on integers; use logical operators like '&&' for booleans".to_string()),
                span,
            );
            return self.intern(Type::Error);
        }

        ty
    }

    fn logical_type_id(
        &mut self,
        op: &BinaryOp,
        lhs: TypeId,
        rhs: TypeId,
        span: Option<Span>,
    ) -> TypeId {
        let Some(ty) = self.same_type(lhs, rhs, span.clone()) else {
            return self.intern(Type::Error);
        };

        if !matches!(self.types[ty.0], Type::Bool) {
            let ty_name = self.type_name(ty);
            let msg = format!(
                "operator '{}' cannot be applied to operands of type '{}'",
                op, ty_name
            );
            self.report_error(msg, None, span);
        }

        self.intern(Type::Bool)
    }

    fn comparison_type_id(
        &mut self,
        op: &BinaryOp,
        lhs: TypeId,
        rhs: TypeId,
        span: Option<Span>,
    ) -> TypeId {
        let Some(ty) = self.same_type(lhs, rhs, span.clone()) else {
            return self.intern(Type::Error);
        };

        let is_ordering_op = matches!(
            op,
            BinaryOp::Gt | BinaryOp::Lt | BinaryOp::Gte | BinaryOp::Lte
        );

        if is_ordering_op && !self.is_numeric(ty) {
            let ty_name = self.type_name(ty);
            let msg = format!(
                "operator '{}' cannot be applied to operands of type '{}'",
                op, ty_name
            );
            self.report_error(msg, None, span);
            return self.intern(Type::Error);
        }

        self.intern(Type::Bool)
    }

    fn arithmetic_type_id(
        &mut self,
        op: &BinaryOp,
        lhs: TypeId,
        rhs: TypeId,
        span: Option<Span>,
    ) -> TypeId {
        let Some(ty) = self.same_type(lhs, rhs, span.clone()) else {
            return self.intern(Type::Error);
        };

        if !self.is_numeric(ty) {
            let lhs_name = self.type_name(lhs);
            self.report_error(
                format!(
                    "operator '{}' cannot be applied to operands of type '{}'",
                    op, lhs_name
                ),
                None,
                span,
            );
            return self.intern(Type::Error);
        }

        ty
    }

    fn same_type(&mut self, lhs: TypeId, rhs: TypeId, span: Option<Span>) -> Option<TypeId> {
        if self.is_error(lhs) || self.is_error(rhs) {
            return None;
        }
        if !self.is_compatible(lhs, rhs) {
            let (l, r) = (self.type_name(lhs), self.type_name(rhs));
            self.type_mismatch_error(l, r, span);
            return None;
        }
        Some(lhs)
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

    fn is_bare_int(&self, module: &HIRModule, id: ExprId) -> bool {
        matches!(
            module.exprs[id.0].kind,
            HIRExprKind::Literal(HIRExprLiteral::INT(_))
        )
    }

    fn check_operands(
        &mut self,
        module: &HIRModule,
        resolver: &Resolver,
        lhs: ExprId,
        rhs: ExprId,
        hint: Option<TypeId>,
    ) -> (TypeId, TypeId) {
        //If the left side is a bare int literal check the right first
        if self.is_bare_int(module, lhs) {
            let right_ty = self.check_expr(module, resolver, rhs, hint);
            let left_ty = self.check_expr(module, resolver, lhs, Some(right_ty));
            (left_ty, right_ty)
        } else {
            let left_ty = self.check_expr(module, resolver, lhs, hint);
            let right_ty = self.check_expr(module, resolver, rhs, Some(left_ty));
            (left_ty, right_ty)
        }
    }
}
