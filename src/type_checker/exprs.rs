use crate::{
    ast::BinaryOp,
    diagnostics::Span,
    hir::{ExprId, HIRExprKind, HIRExprLiteral, HIRModule},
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
            HIRExprKind::Literal(lit) => self.expr_lit_type_id(lit),
            HIRExprKind::Bind {
                ty: annotation,
                init,
                ..
            } => {
                let annotated = annotation.map(|ty_id| self.check_type_node(module, ty_id));
                let init_ty =
                    init.map(|init_id| (init_id, self.check_expr(module, resolver, init_id)));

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
                        self.report_ice("The parser should have blocked bindings that lack both an annotation and an instantiation".to_string(),
                            Some(expr.span.clone()));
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

                let def_kind = &resolver.definitions[def_id.0].kind;
                let def_id = match def_kind {
                    DefKind::Bind { id } => id,
                    _ => todo!("Cater for more namers"),
                };
                let def_ty_id = self.check_expr(module, resolver, *def_id);
                def_ty_id
            }
            HIRExprKind::Binary { op, lhs, rhs, .. } => {
                let left_ty_id = self.check_expr(module, resolver, *lhs);
                let right_ty_id = self.check_expr(module, resolver, *rhs);
                match op {
                    BinaryOp::Add
                    | BinaryOp::Minus
                    | BinaryOp::Mul
                    | BinaryOp::Div
                    | BinaryOp::Modulus => self.arithmetic_type_id(
                        op,
                        left_ty_id,
                        right_ty_id,
                        Some(expr.span.clone()),
                    ),
                    BinaryOp::Eq
                    | BinaryOp::Neq
                    | BinaryOp::Gt
                    | BinaryOp::Lt
                    | BinaryOp::Gte
                    | BinaryOp::Lte => self.comparison_type_id(
                        op,
                        left_ty_id,
                        right_ty_id,
                        Some(expr.span.clone()),
                    ),
                    BinaryOp::LogicalOr | BinaryOp::LogicalAnd => {
                        self.logical_type_id(op, left_ty_id, right_ty_id, Some(expr.span.clone()))
                    }

                    BinaryOp::BitAnd | BinaryOp::BitOr => {
                        self.bitwise_type_id(op, left_ty_id, right_ty_id, Some(expr.span.clone()))
                    }

                    BinaryOp::Shr | BinaryOp::Shl => {
                        self.shift_type_id(op, left_ty_id, right_ty_id, Some(expr.span.clone()))
                    }
                    _ => todo!("Support more binary operators"),
                }
            }
            _ => todo!("Support more expressions"),
        };

        self.in_progress[expr_id.0] = false; //Completed
        self.expr_types[expr_id.0] = Some(ty_id);
        ty_id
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

    fn expr_lit_type_id(&mut self, lit: &HIRExprLiteral) -> TypeId {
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
