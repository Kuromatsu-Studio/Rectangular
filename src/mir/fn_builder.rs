use crate::{
    hir::{ExprId, HIRExprKind, HIRModule},
    mir::{
        MIRBuilder,
        structures::{Local, Operand, Statement},
    },
};

struct FnBuilder<'b, 'a> {
    mir: &'b mut MIRBuilder<'a>,
    locals: Vec<Local>,
    statements: Vec<Statement>,
}

impl<'b, 'a> FnBuilder<'b, 'a> {
    fn lower_expr(&mut self, expr_id: ExprId, module: &HIRModule) -> Option<Operand> {
        let expr = &module.exprs[expr_id.0];
        let ty_id = self.mir.expr_types[expr_id.0]?;
        let ty = self.mir.lower_ty(self.mir.types, ty_id);

        match &expr.kind {
            HIRExprKind::Literal(lit) => self.mir.lower_literal(lit, ty),
            _ => None,
        }
    }
}
