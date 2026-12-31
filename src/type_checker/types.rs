use crate::{
    diagnostics::Span,
    hir::{HIRModule, HIRTypeKind, Prim, TypeNodeId},
    resolver::{DefId, DefKind, Resolver},
    type_checker::{TypeChecker, attrs::Attr, eval::Value},
};

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub struct TypeId(pub usize);

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub struct StructId(pub usize);

#[derive(Debug, Clone)]
pub struct StructInfo {
    pub attrs: Vec<(Attr, Span)>,
    pub name: Option<String>,
    pub members: Vec<(String, TypeId)>,
}

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub enum Type {
    U0,
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    U64,
    I64,
    USIZE,
    ISIZE,
    Bool,
    F32,
    F64,
    C8,
    C16,
    C32,
    TYPE,
    Noreturn,
    Pointer(TypeId),
    Lambda { params: Vec<TypeId>, ret: TypeId },
    Struct(StructId),
    Error,
}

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
            HIRTypeKind::Struct { members, attrs } => {
                let key = (type_node_id, self.frame.clone());
                if !self.mapped_structs.contains_key(&key) {
                    let attrs = self.check_attrs(module, attrs);

                    let struct_id = self.next_struct_id();
                    self.struct_infos.push(StructInfo {
                        attrs,
                        name: None,
                        members: Vec::new(),
                    });
                    self.mapped_structs.insert(key.clone(), struct_id);

                    let mems: Vec<(String, TypeId)> = members
                        .iter()
                        .map(|p| (p.name.clone(), self.check_type_node(resolver, module, p.ty)))
                        .collect();
                    self.struct_infos[struct_id.0].members = mems;
                }

                let sid = self.mapped_structs[&key];
                self.intern(Type::Struct(sid))
            }
            HIRTypeKind::Path(_) => {
                let found = resolver.type_refs[type_node_id.0]
                    .and_then(|def_id| self.type_of_def(module, resolver, def_id));
                match found {
                    Some(ty) => ty,
                    None => self.intern(Type::Error),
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

    fn next_struct_id(&mut self) -> StructId {
        let id = self.current_struct_id;
        self.current_struct_id += 1;
        StructId(id)
    }

    pub fn type_of_def(
        &mut self,
        module: &HIRModule,
        resolver: &Resolver,
        def_id: DefId,
    ) -> Option<TypeId> {
        if let DefKind::Param { lambda, index } = resolver.definitions[def_id.0].kind {
            return match self.frame.get(index) {
                Some((owner, Value::Type(ty))) if *owner == lambda => Some(*ty),
                _ => None,
            };
        }
        match self.eval_def(&def_id, module, resolver)? {
            Value::Type(ty_id) => Some(ty_id),
            _ => {
                self.report_error("This is not a type".to_string(), None, None);
                None
            }
        }
    }

    pub fn max_of_type(&mut self, ty: TypeId) -> i128 {
        let ty_ = self.types[ty.0].clone();
        let ty_name = self.type_name(ty);

        match ty_ {
            Type::U8 => i128::from(u8::MAX),
            Type::I8 => i128::from(i8::MAX),
            Type::U16 => i128::from(i16::MAX),
            Type::I16 => i128::from(i16::MAX),
            Type::U32 => i128::from(u32::MAX),
            Type::I32 => i128::from(i32::MAX),
            Type::U64 => i128::from(u64::MAX),
            Type::I64 => i128::from(i64::MAX),
            Type::ISIZE => isize::MAX as i128,
            Type::USIZE => usize::MAX as i128,
            _ => self.report_ice(
                format!("Cannot deduce the max value of the type '{}'", ty_name),
                None,
            ),
        }
    }

    pub fn min_of_type(&mut self, ty: TypeId) -> i128 {
        let ty_ = self.types[ty.0].clone();
        let ty_name = self.type_name(ty);

        match ty_ {
            Type::U8 => i128::from(u8::MIN),
            Type::I8 => i128::from(i8::MIN),
            Type::U16 => i128::from(u16::MIN),
            Type::I16 => i128::from(i16::MIN),
            Type::U32 => i128::from(u32::MIN),
            Type::I32 => i128::from(i32::MIN),
            Type::U64 => i128::from(u64::MIN),
            Type::I64 => i128::from(i64::MIN),
            Type::ISIZE => isize::MIN as i128,
            Type::USIZE => usize::MIN as i128,
            _ => self.report_ice(
                format!("Cannot deduce the min value of the type '{}'", ty_name),
                None,
            ),
        }
    }
}
