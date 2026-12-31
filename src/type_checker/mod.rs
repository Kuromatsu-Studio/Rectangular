pub mod attrs;
pub mod binary_ops;
pub mod eval;
pub mod exprs;
pub mod printer;
pub mod types;

use std::collections::HashMap;

use crate::{
    diagnostics::{CompilerError, Diag, Span},
    hir::{ExprId, HIRModule, TypeNodeId},
    resolver::{DefId, Resolver},
    type_checker::{
        attrs::Attr,
        eval::{EvalState, Value},
        types::{StructId, StructInfo, Type, TypeId},
    },
};

pub struct TypeChecker {
    in_progress: Vec<bool>,
    diagnostics: Diag,
    types: Vec<Type>,
    mapped_types: HashMap<Type, TypeId>,
    mapped_structs: HashMap<(TypeNodeId, Vec<(ExprId, Value)>), StructId>,
    let_attrs: HashMap<ExprId, Vec<(Attr, Span)>>,
    expr_types: Vec<Option<TypeId>>,
    return_type_stack: Vec<TypeId>,
    struct_infos: Vec<StructInfo>,
    current_struct_id: usize,
    def_values: HashMap<(DefId, Vec<(ExprId, Value)>), EvalState>,
    frame: Vec<(ExprId, Value)>,
    call_depth: usize,
    corrupted: bool,
}

impl TypeChecker {
    pub fn new(diagnostics: Diag) -> Self {
        TypeChecker {
            diagnostics,
            in_progress: Vec::new(),
            expr_types: Vec::new(),
            types: Vec::new(),
            return_type_stack: Vec::new(),
            mapped_types: HashMap::new(),
            let_attrs: HashMap::new(),
            mapped_structs: HashMap::new(),
            def_values: HashMap::new(),
            struct_infos: Vec::new(),
            frame: Vec::new(),
            current_struct_id: 0,
            call_depth: 0,
            corrupted: false,
        }
    }

    pub fn check(&mut self, hir_module: &HIRModule, resolver: &Resolver) {
        self.expr_types = vec![None; hir_module.exprs.len()];
        self.in_progress = vec![false; hir_module.exprs.len()];

        for root in &hir_module.roots {
            self.check_expr(hir_module, resolver, *root, None);
        }
    }

    pub fn intern(&mut self, ty: Type) -> TypeId {
        if let Some(&id) = self.mapped_types.get(&ty) {
            return id;
        }

        let id = TypeId(self.types.len());
        self.types.push(ty.clone());
        self.mapped_types.insert(ty, id);
        id
    }

    pub fn is_compatible(&self, a: TypeId, b: TypeId) -> bool {
        a == b || self.is_error(a) || self.is_error(b) || self.is_noreturn(a) || self.is_noreturn(b)
    }

    pub fn is_error(&self, id: TypeId) -> bool {
        matches!(self.types[id.0], Type::Error)
    }

    pub fn is_noreturn(&self, id: TypeId) -> bool {
        matches!(self.types[id.0], Type::Noreturn)
    }

    pub fn is_numeric(&self, id: TypeId) -> bool {
        matches!(
            self.types[id.0],
            Type::I8
                | Type::U8
                | Type::I16
                | Type::U16
                | Type::I32
                | Type::U32
                | Type::I64
                | Type::U64
                | Type::USIZE
                | Type::ISIZE
                | Type::F32
                | Type::F64
        )
    }

    pub fn is_integer(&self, id: TypeId) -> bool {
        matches!(
            self.types[id.0],
            Type::I8
                | Type::U8
                | Type::I16
                | Type::U16
                | Type::I32
                | Type::U32
                | Type::I64
                | Type::U64
                | Type::USIZE
                | Type::ISIZE
        )
    }

    pub fn is_float(&self, id: TypeId) -> bool {
        matches!(self.types[id.0], Type::F32 | Type::F64)
    }

    pub fn is_signed(&self, id: TypeId) -> bool {
        matches!(
            self.types[id.0],
            Type::I8 | Type::I16 | Type::I32 | Type::I64 | Type::ISIZE | Type::F32 | Type::F64
        )
    }

    pub fn type_mismatch_error(
        &mut self,
        expected_type: String,
        actual_type: String,
        hint: Option<String>,
        span: Option<Span>,
    ) {
        let msg = format!(
            "Expected type '{}' but got '{}'",
            expected_type, actual_type
        );
        self.report_error(msg, hint, span);
    }

    pub fn type_name(&self, id: TypeId) -> String {
        match &self.types[id.0] {
            Type::U0 => "u0".to_string(),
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
            Type::TYPE => "type".to_string(),
            Type::Noreturn => "noreturn".to_string(),
            Type::Pointer(inner) => {
                format!("*{}", self.type_name(*inner))
            }
            Type::Lambda { params, ret } => {
                let param_names: Vec<String> =
                    params.iter().map(|param| self.type_name(*param)).collect();

                let ret_name = self.type_name(*ret);
                format!("fn({}): {}", param_names.join(", "), ret_name)
            }
            Type::Struct(id) => {
                let struct_info = &self.struct_infos[id.0];
                match &struct_info.name {
                    Some(name) => name.clone(),
                    None => {
                        let fields: String = struct_info
                            .members
                            .iter()
                            .map(|(field_name, field_ty)| {
                                format!("{}: {}", field_name, self.type_name(*field_ty))
                            })
                            .collect::<Vec<_>>()
                            .join(", ");

                        let i = id.0;

                        format!("struct#{i}{{{fields}}}")
                    }
                }
            }
            Type::Error => "<error>".to_string(),
        }
    }

    pub fn lookup(&self, id: TypeId) -> Type {
        self.types[id.0].clone()
    }

    pub fn report_error(&mut self, msg: String, hint: Option<String>, span: Option<Span>) {
        self.corrupted = true;
        self.diagnostics
            .borrow_mut()
            .report(CompilerError::error(msg, span, hint));
    }

    pub fn report_ice(&mut self, msg: String, span: Option<Span>) -> ! {
        self.corrupted = true;
        self.diagnostics
            .borrow_mut()
            .report_ice(CompilerError::ice(msg, span, None))
    }

    pub fn is_corrupted(&self) -> bool {
        self.corrupted
    }

    pub fn let_attrs(&self) -> &HashMap<ExprId, Vec<(Attr, Span)>> {
        &self.let_attrs
    }

    pub fn types_slice(&self) -> &[Type] {
        &self.types
    }

    pub fn expr_types_slice(&self) -> &[Option<TypeId>] {
        &self.expr_types
    }

    pub fn struct_infos_slice(&self) -> &[StructInfo] {
        &self.struct_infos
    }

    pub fn mapped_type_id(&self, ty: &Type) -> Option<TypeId> {
        self.mapped_types.get(ty).copied()
    }

    pub fn type_name_at(&self, idx: usize) -> String {
        self.type_name(TypeId(idx))
    }

    pub fn mapped_struct_node(&self, struct_id: StructId) -> Option<TypeNodeId> {
        self.mapped_structs
            .iter()
            .find_map(|(key, sid)| (*sid == struct_id).then_some(key.0))
    }
}
