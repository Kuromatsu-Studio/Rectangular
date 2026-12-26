#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub struct TypeId(pub usize);

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub struct StructId(pub usize);

#[derive(Debug, Clone)]
pub struct StructInfo {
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
