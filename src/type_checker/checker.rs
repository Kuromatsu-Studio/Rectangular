use std::collections::HashMap;

use crate::{
    diagnostics::{CompilerError, Diag, Span},
    hir::{ExprId, HIRExprKind, HIRExprLiteral, HIRModule},
    resolver::{DefKind, Resolver},
    type_checker::types::{Type, TypeId},
};

pub struct TypeChecker {
    in_progress: Vec<bool>,
    diagnostics: Diag,
    pub types: Vec<Type>,
    pub mapped_types: HashMap<Type, TypeId>,
    pub expr_types: Vec<Option<TypeId>>,
    corrupted: bool,
}

impl TypeChecker {
    pub fn new(diagnostics: Diag) -> Self {
        TypeChecker {
            diagnostics,
            in_progress: Vec::new(),
            expr_types: Vec::new(),
            types: Vec::new(),
            mapped_types: HashMap::new(),
            corrupted: false,
        }
    }

    pub fn check(&mut self, hir_module: &HIRModule, resolver: &Resolver) {
        self.expr_types = vec![None; hir_module.exprs.len()];
        self.in_progress = vec![false; hir_module.exprs.len()];

        for root in &hir_module.roots {
            self.check_expr(hir_module, resolver, *root);
        }
    }

    fn intern(&mut self, ty: Type) -> TypeId {
        if let Some(&id) = self.mapped_types.get(&ty) {
            return id;
        }

        let id = TypeId(self.types.len());
        self.types.push(ty.clone());
        self.mapped_types.insert(ty, id);
        id
    }

    fn check_expr(&mut self, module: &HIRModule, resolver: &Resolver, expr_id: ExprId) -> TypeId {
        if let Some(done) = self.expr_types[expr_id.0] {
            return done;
        }
        let expr = &module.exprs[expr_id.0];

        if self.in_progress[expr_id.0] {
            self.report_error(
                "Cycle while computing the type of this expression".to_string(),
                Some(expr.span.clone()),
            );
            return self.intern(Type::Error);
        }
        self.in_progress[expr_id.0] = true;

        let ty_id = match &expr.kind {
            HIRExprKind::Literal(lit) => self.expr_lit_type_id(lit),
            HIRExprKind::Bind { init, .. } => {
                if let Some(init_id) = init {
                    self.check_expr(module, resolver, *init_id)
                } else {
                    todo!("bind without an initializer")
                }
            }
            HIRExprKind::Identifier(_) => {
                let def_id =
                    &resolver.refs[expr_id.0].expect("Name resolver should have fixed this issue");
                let def_kind = &resolver.definitions[def_id.0].kind;
                let def_id = match def_kind {
                    DefKind::Bind { id } => id,
                    _ => todo!("Cater for more namers"),
                };
                let def_ty_id = self.check_expr(module, resolver, *def_id);
                def_ty_id
            }
            HIRExprKind::Binary { op, lhs, rhs, .. } => {
                let left_ty_id = self.check_expr(module, resolver, *lhs);
                let right_ty_id = self.check_expr(module, resolver, *rhs);
                left_ty_id
            }
            _ => todo!("Support more expressions"),
        };

        self.in_progress[expr_id.0] = false; //Completed
        self.expr_types[expr_id.0] = Some(ty_id);
        ty_id
    }

    fn expr_lit_type_id(&mut self, lit: &HIRExprLiteral) -> TypeId {
        let ty = match lit {
            HIRExprLiteral::I8(_) => Type::I8,
            HIRExprLiteral::U8(_) => Type::U8,
            HIRExprLiteral::I16(_) => Type::I16,
            HIRExprLiteral::U16(_) => Type::U16,
            HIRExprLiteral::I32(_) => Type::I32,
            HIRExprLiteral::U32(_) => Type::U32,
            HIRExprLiteral::U64(_) => Type::U64,
            HIRExprLiteral::I64(_) => Type::I64,
            HIRExprLiteral::USIZE(_) => Type::USIZE,
            HIRExprLiteral::ISIZE(_) => Type::ISIZE,
            HIRExprLiteral::Bool(_) => Type::Bool,
            HIRExprLiteral::F32(_) => Type::F32,
            HIRExprLiteral::F64(_) => Type::F64,
            HIRExprLiteral::Char8(_) => Type::C8,
            HIRExprLiteral::Char16(_) => Type::C16,
            HIRExprLiteral::Char32(_) => Type::C32,
            _ => todo!("Support all literals"),
        };
        let ty_id = self.intern(ty);
        ty_id
    }

    fn compatible(&self, a: TypeId, b: TypeId) -> bool {
        a == b || self.is_error(a) || self.is_error(b)
    }

    fn is_error(&self, id: TypeId) -> bool {
        matches!(self.types[id.0], Type::Error)
    }

    fn type_name(&self, id: TypeId) -> String {
        match &self.types[id.0] {
            Type::I8 => "i8".to_string(),
            Type::U8 => "u8".to_string(),
            Type::I16 => "i16".to_string(),
            Type::U16 => "u16".to_string(),
            Type::I32 => "i32".to_string(),
            Type::U32 => "u32".to_string(),
            Type::I64 => "i64".to_string(),
            Type::U64 => "u64".to_string(),
            Type::USIZE => "usize".to_string(),
            Type::ISIZE => "isize".to_string(),
            Type::Bool => "bool".to_string(),
            Type::F32 => "f32".to_string(),
            Type::F64 => "f64".to_string(),
            Type::C8 => "c8".to_string(),
            Type::C16 => "c16".to_string(),
            Type::C32 => "c32".to_string(),
            Type::Pointer(inner) => {
                format!("*{}", self.type_name(*inner))
            }
            Type::Error => "<error>".to_string(),
        }
    }

    fn report_error(&mut self, msg: String, span: Option<Span>) {
        self.corrupted = true;
        self.diagnostics
            .borrow_mut()
            .report(CompilerError::error(msg, span, None));
    }

    fn report_ice(&mut self, msg: String, span: Option<Span>) {
        self.corrupted = true;
        self.diagnostics
            .borrow_mut()
            .report(CompilerError::ice(msg, span, None));
    }

    pub fn is_corrupted(&self) -> bool {
        self.corrupted
    }
}
