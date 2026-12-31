use crate::{
    diagnostics::Span,
    hir::{AttrId, ExprId, HIRExprKind, HIRModule},
    instrincs::{INTRINSICS, IntrinsicKind},
    type_checker::{TypeChecker, eval::Value},
};

#[derive(Debug, Clone)]
pub enum Attr {
    Mut,
    Pub,
    Packed,
    Extern,
    Align(u32),
    Custom { value: Value },
}

impl Attr {
    pub fn info(&self) -> (&'static str, &'static [AttrTarget]) {
        use AttrTarget::*;
        match self {
            Attr::Mut => ("mut", &[Variable]),
            Attr::Pub => ("pub", &[Variable, Function]),
            Attr::Packed => ("packed", &[Struct]),
            Attr::Extern => ("extern", &[Variable, Function]),
            Attr::Align(_) => ("align", &[Struct, Variable, Function]),
            _ => todo!("Support custom attributes"),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum AttrTarget {
    Struct,
    Variable,
    Function,
}

impl TypeChecker {
    pub fn check_attrs(&mut self, module: &HIRModule, attrs: &[AttrId]) -> Vec<(Attr, Span)> {
        let mut out = Vec::new();
        let mut seen = Vec::new();
        for attr in attrs {
            let attr = &module.attrs[attr.0];
            let attr_parts = self.attr_parts(module, attr.value);
            match attr_parts {
                Some((name, _)) => {
                    let Some(intrinsic) = INTRINSICS.iter().find(|i| i.name == name) else {
                        self.report_error(
                            format!("Custom attributes like '{}' aren't supported yet", name),
                            None,
                            Some(attr.span.clone()),
                        );
                        continue;
                    };

                    if seen.contains(&name) {
                        self.report_error(
                            format!("'{}' attribute is given more than once", name),
                            None,
                            Some(attr.span.clone()),
                        );
                        continue;
                    }
                    seen.push(name);

                    let span = attr.span.clone();

                    match intrinsic.kind {
                        IntrinsicKind::Mut => out.push((Attr::Mut, span)),
                        IntrinsicKind::Pub => out.push((Attr::Pub, span)),
                        IntrinsicKind::Packed => out.push((Attr::Packed, span)),
                        IntrinsicKind::Extern => out.push((Attr::Extern, span)),
                        _ => self.report_ice("Not supported yet".to_string(), Some(span)),
                    }
                }
                None => self.report_error(
                    "Not a valid attribute".to_string(),
                    None,
                    Some(attr.span.clone()),
                ),
            }
        }
        out
    }

    fn attr_parts<'m>(
        &mut self,
        module: &'m HIRModule,
        value: ExprId,
    ) -> Option<(&'m str, &'m [ExprId])> {
        match &module.exprs[value.0].kind {
            HIRExprKind::Identifier(name) => Some((name.as_str(), &[])),
            HIRExprKind::Call { callee, args } => match &module.exprs[callee.0].kind {
                HIRExprKind::Identifier(name) => Some((name.as_str(), args.as_slice())),
                _ => None,
            },
            _ => None,
        }
    }
}
