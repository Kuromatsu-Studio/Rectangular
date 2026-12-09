use crate::{
    ast::ASTExpr,
    diagnostics::Span,
    hir::{ExprId, attrs::HIRAttr, hir::AttrId, lowering::HIRLowering},
};

impl HIRLowering {
    pub fn attr_ids(&mut self, attrs: Vec<ASTExpr>) -> Option<Vec<AttrId>> {
        attrs.into_iter().map(|a| self.lower_attr(a)).collect()
    }

    fn push_attr(&mut self, value: ExprId, span: Span) -> AttrId {
        let id = AttrId(self.hir_module.attrs.len());
        self.hir_module.attrs.push(HIRAttr::new(id, value, span));
        id
    }

    fn lower_attr(&mut self, attr: ASTExpr) -> Option<AttrId> {
        let span = attr.span.clone();
        let value = self.lower_expr(attr)?;

        Some(self.push_attr(value, span))
    }
}
