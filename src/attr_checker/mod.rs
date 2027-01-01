use std::collections::HashMap;

use crate::{
    diagnostics::{CompilerError, Diag, Span},
    hir::{ExprId, HIRExprKind, HIRModule},
    resolver::Resolver,
    type_checker::{
        attrs::{Attr, AttrTarget},
        types::StructInfo,
    },
};

mod exprs;

pub struct AttrChecker<'a> {
    let_attrs: &'a HashMap<ExprId, Vec<(Attr, Span)>>,
    module: &'a HIRModule,
    resolver: &'a Resolver,
    struct_infos: &'a [StructInfo],
    diagnostics: Diag,
    corrupted: bool,
}

impl<'a> AttrChecker<'a> {
    pub fn new(
        let_attrs: &'a HashMap<ExprId, Vec<(Attr, Span)>>,
        module: &'a HIRModule,
        resolver: &'a Resolver,
        struct_infos: &'a [StructInfo],
        diagnostics: Diag,
    ) -> Self {
        Self {
            diagnostics,
            struct_infos,
            module,
            resolver,
            let_attrs,
            corrupted: false,
        }
    }

    pub fn run(&mut self) {
        let (structs, lets, module) = (self.struct_infos, self.let_attrs, self.module);

        for info in structs {
            self.check_list(&info.attrs, AttrTarget::Struct);
        }

        for (id, attrs) in lets {
            let target = match module.exprs[id.0].kind {
                HIRExprKind::Let {
                    init: Some(init), ..
                } if matches!(module.exprs[init.0].kind, HIRExprKind::Lambda { .. }) => {
                    AttrTarget::Function
                }
                _ => AttrTarget::Variable,
            };
            self.check_list(attrs, target);
        }

        self.check_assignments();
    }

    fn check_list(&mut self, attrs: &[(Attr, Span)], target: AttrTarget) {
        let mut seen = Vec::new();
        for (attr, span) in attrs {
            let (name, targets) = attr.info();
            if !targets.contains(&target) {
                self.report_error(
                    format!("'{}' attribute can't be used on this target", name),
                    Some(span.clone()),
                );
            } else if seen.contains(&name) {
                self.report_error(
                    format!("{} attribute given more than once", name),
                    Some(span.clone()),
                );
            }
            seen.push(name);
        }
    }

    fn report_error(&mut self, msg: String, span: Option<Span>) {
        self.corrupted = true;
        self.diagnostics
            .borrow_mut()
            .report(CompilerError::error(msg, span, None));
    }

    pub fn is_corrupted(&self) -> bool {
        self.corrupted
    }
}
