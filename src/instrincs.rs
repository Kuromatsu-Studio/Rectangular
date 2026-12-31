use crate::type_checker::attrs::AttrTarget;

#[derive(Clone, Copy)]
pub enum IntrinsicKind {
    Mut,
    Pub,
    Packed,
    Align,
    Extern,
}

pub enum IntrinsicArgs {
    Opaque,
    Exprs,
}

pub struct Intrinsic {
    pub name: &'static str,
    pub kind: IntrinsicKind,
    pub args: IntrinsicArgs,
    pub targets: &'static [AttrTarget],
}

pub const INTRINSICS: &[Intrinsic] = &[
    Intrinsic {
        name: "mut",
        args: IntrinsicArgs::Opaque,
        kind: IntrinsicKind::Mut,
        targets: &[AttrTarget::Variable],
    },
    Intrinsic {
        name: "pub",
        args: IntrinsicArgs::Opaque,
        kind: IntrinsicKind::Pub,
        targets: &[AttrTarget::Variable, AttrTarget::Function],
    },
    Intrinsic {
        name: "packed",
        args: IntrinsicArgs::Opaque,
        kind: IntrinsicKind::Packed,
        targets: &[AttrTarget::Struct],
    },
    Intrinsic {
        name: "align",
        args: IntrinsicArgs::Exprs,
        kind: IntrinsicKind::Align,
        targets: &[
            AttrTarget::Struct,
            AttrTarget::Variable,
            AttrTarget::Function,
        ],
    },
    Intrinsic {
        name: "extern",
        args: IntrinsicArgs::Opaque,
        kind: IntrinsicKind::Extern,
        targets: &[AttrTarget::Variable, AttrTarget::Function],
    },
];

pub fn intrinsic(name: &str) -> Option<&'static Intrinsic> {
    INTRINSICS.iter().find(|intrinsic| intrinsic.name == name)
}

pub fn is_reserved(name: &str) -> bool {
    intrinsic(name).is_some()
}
