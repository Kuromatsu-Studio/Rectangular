use crate::{
    diagnostics::Span,
    hir::hir::{AttrId, ExprId},
};

#[derive(Debug)]
pub struct HIRAttr {
    pub id: AttrId,
    pub value: ExprId,
    pub span: Span,
}

impl HIRAttr {
    pub fn new(id: AttrId, value: ExprId, span: Span) -> HIRAttr {
        HIRAttr { id, value, span }
    }

    pub fn get_id(&self) -> AttrId {
        self.id
    }
}
