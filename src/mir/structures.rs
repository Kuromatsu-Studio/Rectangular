struct LocalId(usize);
struct BlockId(usize);
pub struct FuncId(usize);

pub struct Program {
    functions: Vec<Function>,
}

impl Program {
    pub fn new() -> Self {
        Self {
            functions: Vec::new(),
        }
    }
}

struct Function {
    name: String,
    locals: Vec<Local>,
    param_count: usize,
    ret: Ty,
    blocks: Vec<Block>,
}

pub enum Statement {
    Assign(LocalId, Value),
}

enum Value {
    Use(Operand),
    Binary(BinOp, Operand, Operand),
    Call(FuncId, Vec<Operand>),
}

pub enum Operand {
    Local(LocalId),
    Const(i128, Ty),
}

enum BinOp {
    Add,
    Gt,
    Lt,
    Gte,
    Lte,
}

struct Block {
    statements: Vec<Statement>,
    terminator: Terminator,
}

pub struct Local {
    ty: Ty,
}

pub enum Ty {
    Bool,
    I8,
    I16,
    I32,
    I64,
    Isize,
    U8,
    U16,
    U32,
    U64,
    Usize,
}

enum Terminator {
    Return(Operand),
    Jump(BlockId),
    Branch {
        cond: Operand,
        then_block: BlockId,
        else_block: BlockId,
    },
}
