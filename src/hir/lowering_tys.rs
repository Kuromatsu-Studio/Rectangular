use crate::{
    ast::{ASTType, ASTTypeKind},
    diagnostics::Span,
    hir::{
        hir::TypeNodeId,
        lowering::HIRLowering,
        types::{HIRType, HIRTypeKind, Prim},
    },
};

impl HIRLowering {
    fn push_type(&mut self, kind: HIRTypeKind, span: Span) -> TypeNodeId {
        let id = TypeNodeId(self.hir_module.types.len());
        self.hir_module.types.push(HIRType::new(id, kind, span));
        id
    }

    fn type_ids(&mut self, tys: Vec<ASTType>) -> Option<Vec<TypeNodeId>> {
        tys.into_iter().map(|t| self.lower_type(t)).collect()
    }

    pub fn lower_type(&mut self, ty: ASTType) -> Option<TypeNodeId> {
        let span = ty.span.clone();

        let kind = match ty.kind {
            ASTTypeKind::I8
            | ASTTypeKind::U8
            | ASTTypeKind::U16
            | ASTTypeKind::I16
            | ASTTypeKind::I32
            | ASTTypeKind::U32
            | ASTTypeKind::I64
            | ASTTypeKind::U64
            | ASTTypeKind::ISIZE
            | ASTTypeKind::USIZE
            | ASTTypeKind::F32
            | ASTTypeKind::F64
            | ASTTypeKind::C8
            | ASTTypeKind::C16
            | ASTTypeKind::C32
            | ASTTypeKind::Bool
            | ASTTypeKind::U0
            | ASTTypeKind::Type
            | ASTTypeKind::Noreturn => {
                let primitive = Prim::new(ty.kind);
                HIRTypeKind::Primitive(primitive)
            }
            ASTTypeKind::Pointer(inner) => {
                let inner = self.lower_type(*inner)?;
                HIRTypeKind::Pointer(inner)
            }
            ASTTypeKind::Applied { callee, args } => {
                let hir_callee = self.lower_type(*callee)?;
                let hir_args = self.type_ids(args)?;

                HIRTypeKind::Applied {
                    callee: hir_callee,
                    args: hir_args,
                }
            }
            ASTTypeKind::FunctionPtr {
                type_params,
                return_type,
            } => {
                let params = self.type_ids(type_params)?;
                let ret_ty = self.lower_type(*return_type)?;
                HIRTypeKind::Lambda {
                    params,
                    return_ty: ret_ty,
                }
            }
            ASTTypeKind::Path(path) => HIRTypeKind::Path(path),
            ASTTypeKind::Array(ty, size) => {
                let ty_id = self.lower_type(*ty)?;
                let len_id = self.lower_expr(*size)?;
                HIRTypeKind::Array {
                    ty: ty_id,
                    length: len_id,
                }
            }
            ASTTypeKind::Struct { members } => {
                let struct_members = members
                    .into_iter()
                    .map(|p| self.lower_param(p))
                    .collect::<Option<Vec<_>>>()?;

                HIRTypeKind::Struct {
                    attrs: Vec::new(),
                    members: struct_members,
                }
            }
            ASTTypeKind::None => {
                self.report_ice(
                    "Unknown type node the parser should not have allowed this".to_string(),
                    Some(span.clone()),
                );
            }
        };

        Some(self.push_type(kind, span))
    }
}
