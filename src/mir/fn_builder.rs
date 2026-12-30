use crate::{
    ast::BinaryOp,
    hir::{ExprId, HIRExprKind},
    mir::{
        MIRBuilder,
        structures::{Local, LocalId, Operand, Statement, Ty, Value},
    },
    resolver::DefKind,
};

pub struct FnBuilder<'b, 'a> {
    mir: &'b mut MIRBuilder<'a>,
    pub locals: Vec<Local>,
    pub statements: Vec<Statement>,
}

impl<'b, 'a> FnBuilder<'b, 'a> {
    pub fn new(mir: &'b mut MIRBuilder<'a>) -> Self {
        Self {
            mir,
            locals: Vec::new(),
            statements: Vec::new(),
        }
    }

    pub fn lower_expr(&mut self, expr_id: ExprId) -> Option<Operand> {
        let expr = &self.mir.module.exprs[expr_id.0];
        let ty_id = self.mir.expr_types[expr_id.0]?;
        let ty = self.mir.lower_ty(ty_id);

        match &expr.kind {
            HIRExprKind::Literal(lit) => self.mir.lower_literal(lit, ty),
            HIRExprKind::Binary { op, lhs, rhs } => self.lower_binary(op, *lhs, *rhs, ty),
            HIRExprKind::Identifier(_) => {
                let Some(def_id) = self.mir.resolver.refs[expr_id.0] else {
                    self.mir.report_ice(
                        "The name resolver should have caught undefined variables".to_string(),
                        Some(expr.span.clone()),
                    )
                };

                match self.mir.resolver.definitions[def_id.0].kind {
                    DefKind::Param { index, .. } => Some(Operand::Local(LocalId(index))),
                    _ => self
                        .mir
                        .report_ice("Cannot lower this yet".to_string(), Some(expr.span.clone())),
                }
            }
            _ => None,
        }
    }

    fn lower_binary(&mut self, op: &BinaryOp, lhs: ExprId, rhs: ExprId, ty: Ty) -> Option<Operand> {
        let left = self.lower_expr(lhs)?;
        let right = self.lower_expr(rhs)?;

        let temp = self.new_local(ty);
        let value = Value::Binary(self.mir.lower_binary_op(op), left, right);
        self.statements.push(Statement::Assign(temp, value));

        Some(Operand::Local(temp))
    }

    pub fn new_local(&mut self, ty: Ty) -> LocalId {
        let id = LocalId(self.locals.len());
        self.locals.push(Local { ty });
        id
    }
}
