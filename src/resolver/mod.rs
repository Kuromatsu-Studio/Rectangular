mod definition;

use std::collections::HashMap;

use crate::{
    diagnostics::{CompilerError, Diag, Span},
    hir::{AttrId, ExprId, HIRExpr, HIRExprKind, HIRModule, HIRParam, HIRTypeKind, TypeNodeId},
    instrincs::{IntrinsicArgs, intrinsic, is_reserved},
};

pub fn expr_children(expr: &HIRExpr, out: &mut Vec<ExprId>) {
    match &expr.kind {
        HIRExprKind::Binary { lhs, rhs, .. } => {
            out.push(*lhs);
            out.push(*rhs);
        }
        HIRExprKind::While { condition, body } => {
            out.push(*condition);
            out.push(*body);
        }
        HIRExprKind::If {
            condition,
            if_body,
            else_body,
        } => {
            out.push(*condition);
            out.push(*if_body);
            if let Some(el) = else_body {
                out.push(*el);
            }
        }
        HIRExprKind::Unary { operand, .. } => out.push(*operand),
        HIRExprKind::Index { base, index } => {
            out.push(*base);
            out.push(*index);
        }
        HIRExprKind::Call { callee, args } => {
            out.push(*callee);
            out.extend(args.iter());
        }
        HIRExprKind::Constructor { name, members, .. } => {
            match name {
                Some(name) => out.push(*name),
                None => (),
            }

            out.extend(members.iter().map(|member| member.val));
        }

        HIRExprKind::Comptime { expr: inner, .. } => out.push(*inner),
        HIRExprKind::Array(elems) => out.extend(elems.iter()),
        HIRExprKind::Access { left, .. } => out.push(*left),
        HIRExprKind::Return(inner) => {
            if let Some(e) = inner {
                out.push(*e);
            }
        }
        HIRExprKind::Dereference(inner)
        | HIRExprKind::AddressOf(inner)
        | HIRExprKind::Defer(inner) => out.push(*inner),

        HIRExprKind::Literal(_)
        | HIRExprKind::Identifier(_)
        | HIRExprKind::Lambda { .. }
        | HIRExprKind::LambdaDecl { .. }
        | HIRExprKind::TypeValue(_)
        | HIRExprKind::Block(_)
        | HIRExprKind::Let { .. }
        | HIRExprKind::Break
        | HIRExprKind::Continue => {}
    }
}

fn attr_head<'a>(module: &'a HIRModule, mut id: ExprId) -> Option<&'a str> {
    loop {
        match &module.exprs.get(id.0)?.kind {
            HIRExprKind::Identifier(name) => return Some(name),
            HIRExprKind::Call { callee, .. } => id = *callee,
            HIRExprKind::Access { left, .. } => id = *left,
            _ => return None,
        }
    }
}

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub struct DefId(pub usize);

#[derive(Clone, Copy, Debug)]
pub struct ScopeId(pub usize);

pub struct Scope {
    parent_scope_id: Option<ScopeId>,
    scope_id: ScopeId,
    pub names: HashMap<String, DefId>,
}

#[derive(Debug)]
pub enum DefKind {
    Let { id: ExprId },
    Param { lambda: ExprId, index: usize },
}

pub struct Definition {
    pub id: DefId,
    pub scope: ScopeId,
    pub name: String,
    pub kind: DefKind,
}

pub struct Resolver {
    diagnostics: Diag,
    pub definitions: Vec<Definition>,
    pub scopes: Vec<Scope>,
    pub stack: Vec<ScopeId>,
    pub refs: Vec<Option<DefId>>,
    pub type_refs: Vec<Option<DefId>>,
    corrupted: bool,
}

impl Resolver {
    pub fn new(diagnostics: Diag) -> Self {
        Resolver {
            diagnostics,
            definitions: Vec::new(),
            scopes: Vec::new(),
            stack: Vec::new(),
            refs: Vec::new(),
            type_refs: Vec::new(),
            corrupted: false,
        }
    }

    pub fn resolve(&mut self, hir_module: &HIRModule) {
        self.refs = vec![None; hir_module.exprs.len()];
        self.type_refs = vec![None; hir_module.types.len()];

        self.push_scope();
        self.define_scope(&hir_module, &hir_module.roots);
        for root in &hir_module.roots {
            self.resolve_expr(&hir_module, *root);
        }
        self.pop_scope();
    }

    fn resolve_expr(&mut self, module: &HIRModule, root: ExprId) {
        let expr = module.exprs.get(root.0);

        match expr {
            Some(e) => match &e.kind {
                HIRExprKind::Let {
                    attrs, ty, init, ..
                } => {
                    for attr in attrs {
                        self.resolve_attr(module, *attr);
                    }

                    if let Some(ty) = ty {
                        self.resolve_type(module, *ty);
                    }
                    if let Some(init) = init {
                        self.resolve_expr(module, *init);
                    }
                }

                HIRExprKind::Block(exprs) => {
                    self.push_scope();
                    self.define_scope(module, exprs);
                    for e in exprs {
                        self.resolve_expr(module, *e);
                    }
                    self.pop_scope();
                }
                HIRExprKind::TypeValue(ty) => self.resolve_type(module, *ty),
                HIRExprKind::Lambda { params, body, ret } => {
                    self.push_scope();

                    self.resolve_params(module, params, root);

                    self.resolve_type(module, *ret);

                    self.define_scope(module, &[*body]);
                    self.resolve_expr(module, *body);

                    self.pop_scope();
                }
                HIRExprKind::LambdaDecl { params, ret } => {
                    self.push_scope();
                    self.resolve_params(module, params, root);

                    self.resolve_type(module, *ret);
                    self.pop_scope();
                }

                HIRExprKind::Identifier(name) => {
                    let def = self.lookup(name.as_str());
                    if def.is_none() {
                        self.report(format!("Undefined name '{}'", name), Some(e.span.clone()));
                    }
                    self.refs[root.0] = def;
                }
                _ => {
                    let mut children = Vec::new();
                    expr_children(e, &mut children);
                    for child in children {
                        self.resolve_expr(module, child);
                    }
                }
            },
            None => (),
        }
    }

    fn resolve_type(&mut self, module: &HIRModule, id: TypeNodeId) {
        let ty_node = match module.types.get(id.0) {
            Some(node) => node,
            None => return,
        };

        match &ty_node.kind {
            HIRTypeKind::Primitive(_) => {}
            HIRTypeKind::Path(segments) => {
                if segments.len() != 1 {
                    return;
                }
                let def = self.lookup(&segments[0]);
                if def.is_none() {
                    self.report(
                        format!("Undefined type '{}'", segments[0]),
                        Some(ty_node.span.clone()),
                    );
                }
                self.type_refs[id.0] = def;
            }
            HIRTypeKind::Pointer(inner) => self.resolve_type(module, *inner),
            HIRTypeKind::Lambda { params, return_ty } => {
                for param in params {
                    self.resolve_type(module, *param);
                }
                self.resolve_type(module, *return_ty);
            }
            HIRTypeKind::Applied { callee, args } => {
                self.resolve_type(module, *callee);
                for arg in args {
                    self.resolve_type(module, *arg);
                }
            }
            HIRTypeKind::Array { ty, length } => {
                self.resolve_type(module, *ty);
                self.resolve_expr(module, *length);
            }
            HIRTypeKind::Struct { members, attrs } => {
                for attr in attrs {
                    self.resolve_attr(module, *attr);
                }
                for member in members {
                    for attr in &member.attributes {
                        self.resolve_attr(module, *attr);
                    }
                    self.resolve_type(module, member.ty);
                }
            }
        }
    }

    fn resolve_attr(&mut self, module: &HIRModule, id: AttrId) {
        let value = match module.attrs.get(id.0) {
            Some(attr) => attr.value,
            None => return,
        };

        let head = match attr_head(module, value) {
            Some(head) => head,
            None => {
                self.resolve_expr(module, value);
                return;
            }
        };

        match intrinsic(head) {
            Some(instrinsic) => {
                if matches!(instrinsic.args, IntrinsicArgs::Exprs) {
                    self.resolve_attr_args(module, value);
                }
            }
            None => self.resolve_expr(module, value),
        }
    }

    fn resolve_attr_args(&mut self, module: &HIRModule, value: ExprId) {
        let expr = match module.exprs.get(value.0) {
            Some(expr) => expr,
            None => return,
        };

        if let HIRExprKind::Call { args, .. } = &expr.kind {
            for arg in args {
                self.resolve_expr(module, *arg);
            }
        }
    }

    fn resolve_params(&mut self, module: &HIRModule, params: &Vec<HIRParam>, root: ExprId) {
        let scope_id = match self.stack.last() {
            Some(id) => *id,
            None => return,
        };

        for (index, param) in params.iter().enumerate() {
            if is_reserved(&param.name) {
                self.report(
                    format!("{} is reserved for an instrinsic attribute", param.name),
                    Some(param.span.clone()),
                );
                continue;
            }

            if self.scopes[scope_id.0].names.contains_key(&param.name) {
                self.report(
                    format!("Redefinition of '{}' in the same scope", param.name),
                    Some(param.span.clone()),
                );
                continue;
            }

            for attr in &param.attributes {
                self.resolve_attr(module, *attr);
            }

            self.resolve_type(module, param.ty);

            let def_id = DefId(self.definitions.len());
            self.definitions.push(Definition {
                id: def_id,
                name: param.name.clone(),
                kind: DefKind::Param {
                    lambda: root,
                    index,
                },
                scope: scope_id,
            });

            self.scopes[scope_id.0]
                .names
                .insert(param.name.clone(), def_id);
        }
    }

    fn push_scope(&mut self) {
        let id = ScopeId(self.scopes.len());
        let parent_scope_id = self.stack.last().copied();
        let scope = Scope {
            parent_scope_id,
            scope_id: id,
            names: HashMap::new(),
        };
        self.scopes.push(scope);
        self.stack.push(id);
    }

    fn pop_scope(&mut self) {
        self.stack.pop();
    }

    pub fn report(&mut self, message: String, span: Option<Span>) {
        self.corrupted = true;
        self.diagnostics
            .borrow_mut()
            .report(CompilerError::error(message, span, None));
    }

    pub fn is_corrupted(&self) -> bool {
        self.corrupted
    }
}
