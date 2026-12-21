use core::fmt;

use crate::lexer::TType;

///This is represents binary operators
#[derive(Debug)]
pub enum BinaryOp {
    Add,        //+
    Minus,      //-
    Mul,        //*
    Div,        //`/`
    Gt,         //>
    Shr,        //>>
    Gte,        //>=
    Lt,         //<
    Shl,        //<<
    Lte,        //<=
    Neq,        //`!=`
    Eq,         //==
    LogicalOr,  // ||
    LogicalAnd, // &&
    BitOr,      // |
    BitAnd,     // &
    BitXor,     // ^
    Modulus,    //%
    Assign,     //=
    AddAssign,  //+=
    SubAssign,  //-=
    MulAssign,  //*=
    DivAssign,  //`/=`
    Range,      //..
    Invalid,
}

impl BinaryOp {
    pub fn new(ttype: &TType) -> Self {
        match ttype {
            TType::Plus => BinaryOp::Add,
            TType::Minus => BinaryOp::Minus,
            TType::Asterisk => BinaryOp::Mul,
            TType::Slash => BinaryOp::Div,
            TType::AddAssign => BinaryOp::AddAssign,
            TType::SubAssign => BinaryOp::SubAssign,
            TType::MulAssign => BinaryOp::MulAssign,
            TType::DivAssign => BinaryOp::DivAssign,
            TType::Assign => BinaryOp::Assign,
            TType::Percent => BinaryOp::Modulus,
            TType::Gt => BinaryOp::Gt,
            TType::Lt => BinaryOp::Lt,
            TType::Gte => BinaryOp::Gte,
            TType::Lte => BinaryOp::Lte,
            TType::Neq => BinaryOp::Neq,
            TType::Equality => BinaryOp::Eq,
            TType::DoublePipe => BinaryOp::LogicalOr,
            TType::DoubleAmpersand => BinaryOp::LogicalAnd,
            TType::Pipe => BinaryOp::BitOr,
            TType::Ampersand => BinaryOp::BitAnd,
            TType::Caret => BinaryOp::BitXor,
            TType::DoubleRAngle => BinaryOp::Shr,
            TType::DoubleLAngle => BinaryOp::Shl,
            TType::Range => BinaryOp::Range,
            _ => BinaryOp::Invalid,
        }
    }

    pub fn is_valid(ttype: &TType) -> bool {
        match ttype {
            TType::Plus
            | TType::Minus
            | TType::Asterisk
            | TType::AddAssign
            | TType::SubAssign
            | TType::MulAssign
            | TType::DivAssign
            | TType::Slash
            | TType::Gt
            | TType::Lt
            | TType::Neq
            | TType::Equality
            | TType::Assign
            | TType::Lte
            | TType::Gte
            | TType::Pipe
            | TType::Ampersand
            | TType::DoubleAmpersand
            | TType::DoublePipe
            | TType::DoubleRAngle
            | TType::DoubleLAngle
            | TType::Percent
            | TType::Range
            | TType::Caret => true,
            _ => false,
        }
    }

    pub fn is_assignment(&self) -> bool {
        matches!(
            self,
            BinaryOp::AddAssign
                | BinaryOp::MulAssign
                | BinaryOp::DivAssign
                | BinaryOp::Assign
                | BinaryOp::SubAssign
        )
    }
}

impl fmt::Display for BinaryOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let symbol = match self {
            BinaryOp::Add => "+",
            BinaryOp::Minus => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Gt => ">",
            BinaryOp::Shr => ">>",
            BinaryOp::Gte => ">=",
            BinaryOp::Lt => "<",
            BinaryOp::Shl => "<<",
            BinaryOp::Lte => "<=",
            BinaryOp::Neq => "!=",
            BinaryOp::Eq => "==",
            BinaryOp::LogicalOr => "||",
            BinaryOp::LogicalAnd => "&&",
            BinaryOp::BitOr => "|",
            BinaryOp::BitAnd => "&",
            BinaryOp::BitXor => "^",
            BinaryOp::Modulus => "%",
            BinaryOp::Assign => "=",
            BinaryOp::AddAssign => "+=",
            BinaryOp::SubAssign => "-=",
            BinaryOp::MulAssign => "*=",
            BinaryOp::DivAssign => "/=",
            BinaryOp::Range => "..",
            BinaryOp::Invalid => "<invalid>",
        };

        write!(f, "{symbol}")
    }
}

///This represents prefix operators
#[derive(Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,    //-
    Not,    //`!`
    BitNot, //~
    Invalid,
}

impl fmt::Display for UnaryOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let symbol = match self {
            UnaryOp::Neg => "-",
            UnaryOp::Not => "!",
            UnaryOp::BitNot => "~",
            UnaryOp::Invalid => "<invalid>",
        };
        write!(f, "{symbol}")
    }
}

impl UnaryOp {
    pub fn new(ttype: &TType) -> Self {
        match ttype {
            TType::Bang => UnaryOp::Not,
            TType::Minus => UnaryOp::Neg,
            TType::Tilde => UnaryOp::BitNot,
            _ => UnaryOp::Invalid,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub enum Precedence {
    Lowest = 0,
    Assignment, // =
    Range,      // ..
    Coalesce,   //"??"
    Or,         // ||
    And,        // &&
    Equality,   // == !=
    Comparison, // < > <= >=
    BitwiseOr,  //|
    BitwiseXor, //^
    BitwiseAnd, //&
    Shift,      //<<,>>
    Term,       // + -
    Factor,     // "* / %"
    Call,       // .
    Primary,    //::
}

impl Precedence {
    pub fn token_precedence(ttype: &TType) -> Self {
        match ttype {
            TType::Plus | TType::Minus => Precedence::Term,
            TType::Lt | TType::Gt | TType::Lte | TType::Gte => Precedence::Comparison,
            TType::DoublePipe => Precedence::Or,
            TType::DoubleAmpersand => Precedence::And,
            TType::DoubleRAngle | TType::DoubleLAngle => Precedence::Shift,
            TType::Pipe => Precedence::BitwiseOr,
            TType::Ampersand => Precedence::BitwiseAnd,
            TType::Caret => Precedence::BitwiseXor,
            TType::Neq | TType::Equality => Precedence::Equality,
            TType::Asterisk | TType::Slash | TType::Percent => Precedence::Factor,
            TType::Range => Precedence::Range,
            TType::Assign
            | TType::AddAssign
            | TType::SubAssign
            | TType::MulAssign
            | TType::DivAssign => Precedence::Assignment,
            _ => Precedence::Lowest,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Precedence::Lowest => Precedence::Assignment,
            Precedence::Assignment => Precedence::Range,
            Precedence::Range => Precedence::Coalesce,
            Precedence::Coalesce => Precedence::Or,
            Precedence::Or => Precedence::And,
            Precedence::And => Precedence::Equality,
            Precedence::Equality => Precedence::Comparison,
            Precedence::Comparison => Precedence::BitwiseOr,
            Precedence::BitwiseOr => Precedence::BitwiseXor,
            Precedence::BitwiseXor => Precedence::BitwiseAnd,
            Precedence::BitwiseAnd => Precedence::Shift,
            Precedence::Shift => Precedence::Term,
            Precedence::Term => Precedence::Factor,
            Precedence::Factor => Precedence::Call,
            Precedence::Call => Precedence::Primary,
            Precedence::Primary => Precedence::Primary,
        }
    }

    fn is_right_associative(op: BinaryOp) -> bool {
        matches!(
            op,
            BinaryOp::Assign
                | BinaryOp::AddAssign
                | BinaryOp::SubAssign
                | BinaryOp::MulAssign
                | BinaryOp::DivAssign
        )
    }

    pub fn prec(ttype: &TType) -> Self {
        let op = BinaryOp::new(ttype);
        let op_prec = Precedence::token_precedence(ttype);
        if Precedence::is_right_associative(op) {
            op_prec
        } else {
            op_prec.next()
        }
    }
}
