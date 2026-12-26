use crate::{
    hir::{HIRExprKind, HIRModule, HIRTypeKind, Prim, TypeNodeId},
    resolver::{DefKind, Resolver},
    type_checker::{
        core::TypeChecker,
        types::{Type, TypeId},
    },
};

impl TypeChecker {
    pub fn check_type_node(
        &mut self,
        resolver: &Resolver,
        module: &HIRModule,
        type_node_id: TypeNodeId,
    ) -> TypeId {
        let ty_node = &module.types[type_node_id.0];

        let ty_id = match &ty_node.kind {
            HIRTypeKind::Primitive(prim) => {
                let prim_ty = self.get_prim_types(prim);
                self.intern(prim_ty)
            }
            HIRTypeKind::Lambda { params, return_ty } => {
                let param_tys: Vec<TypeId> = params
                    .iter()
                    .map(|t| self.check_type_node(resolver, module, *t))
                    .collect();

                let ret_ty = self.check_type_node(resolver, module, *return_ty);
                self.intern(Type::Lambda {
                    params: param_tys,
                    ret: ret_ty,
                })
            }
            HIRTypeKind::Path(_) => {
                let Some(def_id) = resolver.type_refs[type_node_id.0] else {
                    return self.intern(Type::Error);
                };

                match resolver.definitions[def_id.0].kind {
                    DefKind::Let { id } => {
                        self.check_expr(module, resolver, id, None);

                        let expr = &module.exprs[id.0];
                        match expr.kind {
                            HIRExprKind::Let { init, .. } => {
                                let struct_id = match init {
                                    Some(init) => match self.mapped_structs.get(&init) {
                                        Some(i) => *i,
                                        None => {self.report_ice("The expression checker should have provided an id for the struct here".to_string(), Some(expr.span.clone())); todo!("Handle")},
                                    },
                                    None => todo!("Handle some crap here too"),
                                };
                                self.intern(Type::Struct(struct_id))
                            }
                            _ => todo!("Add the relevant error"),
                        }
                    }
                    _ => {
                        todo!("Handle other type namers")
                    }
                }
            }
            _ => todo!("Support other type nodes"),
        };

        ty_id
    }

    fn get_prim_types(&self, prim: &Prim) -> Type {
        match prim {
            Prim::U0 => Type::U0,
            Prim::I8 => Type::I8,
            Prim::U8 => Type::U8,
            Prim::I16 => Type::I16,
            Prim::U16 => Type::U16,
            Prim::I32 => Type::I32,
            Prim::U32 => Type::U32,
            Prim::I64 => Type::I64,
            Prim::U64 => Type::U64,
            Prim::ISIZE => Type::ISIZE,
            Prim::USIZE => Type::USIZE,
            Prim::F32 => Type::F32,
            Prim::F64 => Type::F64,
            Prim::Bool => Type::Bool,
            Prim::C8 => Type::C8,
            Prim::C16 => Type::C16,
            Prim::C32 => Type::C32,
            Prim::Type => Type::TYPE,
            Prim::Noreturn => Type::Noreturn,
            Prim::Error => Type::Error,
        }
    }
}
