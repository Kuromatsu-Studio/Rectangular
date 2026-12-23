use crate::{
    ast::BinaryOp,
    diagnostics::Span,
    hir::{ExprId, HIRExprKind, HIRExprLiteral, HIRModule},
    resolver::Resolver,
    type_checker::{
        core::TypeChecker,
        types::{Type, TypeId},
    },
};

impl TypeChecker {
    pub fn binary_op_ty(
        &mut self,
        module: &HIRModule,
        resolver: &Resolver,
        op: &BinaryOp,
        lhs: ExprId,
        rhs: ExprId,
        expected_type: Option<TypeId>,
        span: Option<Span>,
    ) -> TypeId {
        match op {
            BinaryOp::Add | BinaryOp::Minus | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Modulus => {
                let (l, r) = self.check_operands(module, resolver, lhs, rhs, expected_type);
                self.arithmetic_type_id(op, l, r, span)
            }
            BinaryOp::Eq
            | BinaryOp::Neq
            | BinaryOp::Gt
            | BinaryOp::Lt
            | BinaryOp::Gte
            | BinaryOp::Lte => {
                let (l, r) = self.check_operands(module, resolver, lhs, rhs, None);
                self.comparison_type_id(op, l, r, span)
            }
            BinaryOp::AddAssign
            | BinaryOp::SubAssign
            | BinaryOp::MulAssign
            | BinaryOp::DivAssign => {
                let left_ty_id = self.check_expr(module, resolver, lhs, None);
                let right_ty_id = self.check_expr(module, resolver, rhs, Some(left_ty_id));

                self.compound_assign_type_id(op, left_ty_id, right_ty_id, span);
                self.intern(Type::U0)
            }
            BinaryOp::LogicalOr | BinaryOp::LogicalAnd => {
                let bool_ty_id = self.intern(Type::Bool);
                let left_ty_id = self.check_expr(module, resolver, lhs, Some(bool_ty_id));
                let right_ty_id = self.check_expr(module, resolver, rhs, Some(bool_ty_id));

                self.logical_type_id(op, left_ty_id, right_ty_id, span)
            }

            BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor => {
                let (l, r) = self.check_operands(module, resolver, lhs, rhs, expected_type);

                self.bitwise_type_id(op, l, r, span)
            }

            BinaryOp::Shr | BinaryOp::Shl => {
                let left_ty_id = self.check_expr(module, resolver, lhs, expected_type);
                let right_ty_id = self.check_expr(module, resolver, rhs, None);

                self.shift_type_id(op, left_ty_id, right_ty_id, span)
            }
            BinaryOp::Assign => {
                let left_ty_id = self.check_expr(module, resolver, lhs, None);
                let right_ty_id = self.check_expr(module, resolver, rhs, Some(left_ty_id));

                self.assign_ty_id(left_ty_id, right_ty_id, span)
            }
            _ => todo!("Support more binary operators"),
        }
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
            _ => {}
        }
        self.intern(Type::U0)
    }

    pub fn assign_ty_id(&mut self, lhs: TypeId, rhs: TypeId, span: Option<Span>) -> TypeId {
        if self.is_error(lhs) || self.is_error(rhs) {
            return self.intern(Type::Error);
        }

        if !self.is_compatible(lhs, rhs) {
            let expected_name = self.type_name(lhs);
            let actual_name = self.type_name(rhs);
            self.type_mismatch_error(expected_name, actual_name, None, span);
            return self.intern(Type::U0);
        }

        self.intern(Type::U0)
    }

    pub fn shift_type_id(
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

    pub fn bitwise_type_id(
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
            self.type_mismatch_error(l, r, None, span);
            return None;
        }
        Some(lhs)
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

    fn is_bare_int(&self, module: &HIRModule, id: ExprId) -> bool {
        matches!(
            module.exprs[id.0].kind,
            HIRExprKind::Literal(HIRExprLiteral::INT(_))
        )
    }
}
