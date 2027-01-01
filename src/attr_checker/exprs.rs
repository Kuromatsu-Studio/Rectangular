use crate::{
    ast::BinaryOp, attr_checker::AttrChecker, hir::HIRExprKind, resolver::DefKind,
    type_checker::attrs::Attr,
};

impl<'a> AttrChecker<'a> {
    pub fn check_assignments(&mut self) {
        let (module, resolver) = (self.module, self.resolver);

        for expr in module.exprs.iter() {
            let HIRExprKind::Binary {
                op:
                    BinaryOp::Assign | BinaryOp::AddAssign | BinaryOp::SubAssign | BinaryOp::MulAssign,
                lhs,
                ..
            } = &expr.kind
            else {
                continue;
            };
            let Some(def_id) = resolver.refs[lhs.0] else {
                continue;
            };

            let mutable = match resolver.definitions[def_id.0].kind {
                DefKind::Let { id } => self
                    .let_attrs
                    .get(&id)
                    .is_some_and(|attrs| attrs.iter().any(|(a, _)| matches!(a, Attr::Mut))),
                DefKind::Param { .. } => false,
            };

            if !mutable {
                self.report_error(
                    "Cannot assign to immutable binding".to_string(),
                    Some(expr.span.clone()),
                );
            }
        }
    }
}
