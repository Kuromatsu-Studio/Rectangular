use std::collections::HashMap;

use crate::{
    ast::BinaryOp,
    diagnostics::{CompilerError, Diag, Span},
    hir::{ExprId, HIRExprKind, HIRExprLiteral, HIRModule},
    mir::{
        fn_builder::FnBuilder,
        structures::{BinOp, Block, FuncId, Function, Operand, Program, Terminator, Ty},
    },
    resolver::{DefId, Resolver},
    type_checker::types::{Type, TypeId},
};

mod fn_builder;
mod structures;

pub struct MIRBuilder<'a> {
    types: &'a [Type],
    expr_types: &'a [Option<TypeId>],
    module: &'a HIRModule,
    resolver: &'a Resolver,
    func_ids: HashMap<ExprId, FuncId>,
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

    pub fn lower(mut self) -> Program {
        let module = self.module;

        let mut next = 0;
        for id in &module.roots {
            let HIRExprKind::Let {
                name,
                init: Some(init),
                ..
            } = &module.exprs[id.0].kind
            else {
                continue;
            };
            let HIRExprKind::Lambda { .. } = &module.exprs[init.0].kind else {
                continue;
            };

            self.func_ids.insert(*id, FuncId(next));
            next += 1;

            if let Some(function) = self.lower_function(name.clone(), *init) {
                self.program.functions.push(function);
            }
        }

        self.program
    }

    fn lower_function(&mut self, name: String, lambda: ExprId) -> Option<Function> {
        let module = self.module;
        let types = self.types;

        let HIRExprKind::Lambda { body, .. } = &module.exprs[lambda.0].kind else {
            self.report_ice("Expected a lambda".to_string(), None)
        };

        let lambda_ty = self.expr_types[lambda.0]?;
        let Type::Lambda { params, ret } = &types[lambda_ty.0] else {
            self.report_ice("Function doesn't have a lambda type".to_string(), None)
        };
        let ret = self.lower_ty(*ret);
        let param_tys: Vec<Ty> = params.iter().map(|p| self.lower_ty(*p)).collect();

        let mut fn_builder = FnBuilder::new(self);
        for ty in &param_tys {
            fn_builder.new_local(*ty);
        }
        let result = fn_builder.lower_expr(*body)?;

        Some(Function {
            name,
            param_count: param_tys.len(),
            ret,
            locals: fn_builder.locals,
            blocks: vec![Block {
                statements: fn_builder.statements,
                terminator: Terminator::Return(result),
            }],
        })
    }

    fn lower_literal(&mut self, lit: &HIRExprLiteral, ty: Ty) -> Option<Operand> {
        let int_lit = match lit.as_int_i128() {
            Some(int) => int,
            None => self.report_ice("Encountered none integer literal".to_string(), None),
        };
        Some(Operand::Const(int_lit, ty))
    }

    fn lower_ty(&mut self, type_id: TypeId) -> Ty {
        match self.types[type_id.0] {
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

    fn lower_binary_op(&mut self, op: &BinaryOp) -> BinOp {
        match op {
            BinaryOp::Add => BinOp::Add,
            BinaryOp::Gt => BinOp::Gt,
            BinaryOp::Lt => BinOp::Lt,
            BinaryOp::Gte => BinOp::Gte,
            BinaryOp::Lte => BinOp::Lte,
            _ => self.report_ice(format!("Unsupported binary operator in mir '{}'", op), None),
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
