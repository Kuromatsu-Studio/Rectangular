use std::collections::HashMap;

use crate::{
    diagnostics::{CompilerError, Diag, Span},
    hir::{HIRExprLiteral, HIRModule},
    mir::structures::{FuncId, Local, Operand, Program, Statement, Ty},
    resolver::{DefId, Resolver},
    type_checker::types::{Type, TypeId},
};

mod fn_builder;
mod structures;

struct MIRBuilder<'a> {
    types: &'a [Type],
    expr_types: &'a [Option<TypeId>],
    module: &'a HIRModule,
    resolver: &'a Resolver,
    func_ids: HashMap<DefId, FuncId>,
    program: Program,
    diagnostics: Diag,
    corrupted: bool,
}

impl<'a> MIRBuilder<'a> {
    pub fn new(
        diagnostics: Diag,
        module: &'a HIRModule,
        resolver: &'a Resolver,
        types: &'a [Type],
        expr_types: &'a [Option<TypeId>],
    ) -> Self {
        Self {
            module,
            resolver,
            types,
            expr_types,
            program: Program::new(),
            func_ids: HashMap::new(),
            diagnostics,
            corrupted: false,
        }
    }

    fn lower_literal(&mut self, lit: &HIRExprLiteral, ty: Ty) -> Option<Operand> {
        let int_lit = match lit.as_int_i128() {
            Some(int) => int,
            None => self.report_ice("Encountered none integer literal".to_string(), None),
        };
        Some(Operand::Const(int_lit, ty))
    }

    fn lower_ty(&mut self, types: &[Type], type_id: TypeId) -> Ty {
        match types[type_id.0] {
            Type::I8 => Ty::I8,
            Type::U8 => Ty::U8,
            Type::I16 => Ty::I16,
            Type::U16 => Ty::U16,
            Type::I32 => Ty::I32,
            Type::U32 => Ty::U32,
            Type::I64 => Ty::I64,
            Type::U64 => Ty::U64,
            Type::Bool => Ty::Bool,
            Type::ISIZE => Ty::Isize,
            Type::USIZE => Ty::Usize,
            _ => self.report_ice("MIR cant handle all types yet".to_string(), None),
        }
    }

    fn report_ice(&mut self, msg: String, span: Option<Span>) -> ! {
        self.corrupted = true;

        self.diagnostics
            .borrow_mut()
            .report_ice(CompilerError::ice(msg, span, None))
    }

    fn is_corrupted(&self) -> bool {
        self.corrupted
    }
}
