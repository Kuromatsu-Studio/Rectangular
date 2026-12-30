#[derive(Debug, Clone, Copy)]
pub struct LocalId(pub usize);

#[derive(Debug)]
struct BlockId(usize);

#[derive(Debug,Clone,Copy)]
pub struct FuncId(pub usize);

#[derive(Debug)]
pub struct Program {
    pub functions: Vec<Function>,
}

impl Program {
    pub fn new() -> Self {
        Self {
            functions: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub struct Function {
    pub name: String,
    pub locals: Vec<Local>,
    pub param_count: usize,
    pub ret: Ty,
    pub blocks: Vec<Block>,
}

#[derive(Debug)]
pub enum Statement {
    Assign(LocalId, Value),
}

#[derive(Debug)]
pub enum Value {
    Use(Operand),
    Binary(BinOp, Operand, Operand),
    Call(FuncId, Vec<Operand>),
}

#[derive(Debug)]
pub enum Operand {
    Local(LocalId),
    Const(i128, Ty),
}

#[derive(Debug)]
pub enum BinOp {
    Add,
    Gt,
    Lt,
    Gte,
    Lte,
}

#[derive(Debug)]
pub struct Block {
    pub statements: Vec<Statement>,
    pub terminator: Terminator,
}

#[derive(Debug)]
pub struct Local {
    pub ty: Ty,
}

#[derive(Debug, Clone, Copy)]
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

#[derive(Debug)]
pub enum Terminator {
    Return(Operand),
    Jump(BlockId),
    Branch {
        cond: Operand,
        then_block: BlockId,
        else_block: BlockId,
    },
}
