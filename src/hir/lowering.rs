use crate::{
    ast::{ASTExpr, ASTExprKind, ASTParam},
    diagnostics::{CompilerError, Diag, Span},
    hir::{HIRParam, hir::HIRModule},
};

pub struct HIRLowering {
    ast: Vec<ASTExpr>,
    pub hir_module: HIRModule,
    diagnostics: Diag,
    pub corrupted: bool,
}

impl HIRLowering {
    pub fn new(ast: Vec<ASTExpr>, diagnostics: Diag) -> HIRLowering {
        HIRLowering {
            ast,
            hir_module: HIRModule::new(),
            diagnostics,
            corrupted: false,
        }
    }

    pub fn lower(&mut self) -> HIRModule {
        let ast = std::mem::take(&mut self.ast);
        for expr in ast {
            if let Some(id) = self.lower_expr(expr) {
                self.hir_module.roots.push(id);
            }
        }
        std::mem::replace(&mut self.hir_module, HIRModule::new())
    }

    pub fn get_string(&mut self, expr: ASTExpr) -> Option<String> {
        let span = expr.span.clone();
        match expr.kind {
            ASTExprKind::Identifier(name) => Some(name),
            _ => {
                self.report(
                    "Cannot extract string from invalid node".to_string(),
                    Some(span),
                );
                None
            }
        }
    }

    pub fn report_ice(&mut self, message: String, span: Option<Span>) -> ! {
        self.corrupted = true;
        self.diagnostics
            .borrow_mut()
            .report_ice(CompilerError::ice(message, span, None));
    }

    pub fn report(&mut self, message: String, span: Option<Span>) {
        self.corrupted = true;
        self.diagnostics
            .borrow_mut()
            .report(CompilerError::error(message, span, None));
    }

    pub fn lower_param(&mut self, param: ASTParam) -> Option<HIRParam> {
        let param_name = self.get_string(*param.name)?;
        let attributes = self.attr_ids(param.attributes)?;
        let param_ty = self.lower_type(*param.ty)?;

        Some(HIRParam {
            attributes,
            name: param_name,
            ty: param_ty,
            span: param.span,
        })
    }
}
