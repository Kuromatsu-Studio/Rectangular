use std::collections::HashMap;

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
    lets: HashMap<ExprId, LocalId>,
    pub locals: Vec<Local>,
    pub statements: Vec<Statement>,
}

impl<'b, 'a> FnBuilder<'b, 'a> {
    pub fn new(mir: &'b mut MIRBuilder<'a>) -> Self {
        Self {
            mir,
            lets: HashMap::new(),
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
            HIRExprKind::Call { callee, args } => {
                let Some(def_id) = self.mir.resolver.refs[callee.0] else {
                    self.mir.report_ice(
                        "The name resolver should have caught undefined variables".to_string(),
                        Some(expr.span.clone()),
                    )
                };

                let func = match self.mir.resolver.definitions[def_id.0].kind {
                    DefKind::Let { id } => self.mir.func_ids[&id],

                    _ => self.mir.report_ice("Unsupported".to_string(), None),
                };

                let mut lowered = Vec::new();
                for a in args {
                    lowered.push(self.lower_expr(*a)?);
                }

                let temp = self.new_local(ty);
                self.statements
                    .push(Statement::Assign(temp, Value::Call(func, lowered)));
                Some(Operand::Local(temp))
            }
            HIRExprKind::Block(exprs) => {
                let (last, rest) = exprs.split_last()?;

                for e in rest {
                    match self.mir.module.exprs[e.0].kind {
                        HIRExprKind::Let {
                            init: Some(init), ..
                        } => self.lower_let(*e, init)?,
                        _ => {
                            self.lower_expr(*e)?;
                        }
                    }
                }

                self.lower_expr(*last) // this is the block's value
            }
            HIRExprKind::Identifier(_) => {
                let Some(def_id) = self.mir.resolver.refs[expr_id.0] else {
                    self.mir.report_ice(
                        "The name resolver should have caught undefined variables".to_string(),
                        Some(expr.span.clone()),
                    )
                };

                match self.mir.resolver.definitions[def_id.0].kind {
                    DefKind::Param { index, .. } => Some(Operand::Local(LocalId(index))),
                    DefKind::Let { id } => {
                        let Some(&local) = self.lets.get(&id) else {
                            self.mir.report_ice(
                                "This let was used before it was lowered".to_string(),
                                Some(expr.span.clone()),
                            )
                        };
                        Some(Operand::Local(local))
                    }
                }
            }
            _ => None,
        }
    }

    fn lower_let(&mut self, let_id: ExprId, init: ExprId) -> Option<()> {
        let value = self.lower_expr(init)?;
        let ty_id = self.mir.expr_types[let_id.0]?;
        let ty = self.mir.lower_ty(ty_id);
        let local = self.new_local(ty);
        self.statements
            .push(Statement::Assign(local, Value::Use(value)));
        self.lets.insert(let_id, local);
        Some(())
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
