pub enum IntrinsicArgs {
    Opaque,
    Exprs,
}

pub struct Intrinsic {
    pub name: &'static str,
    pub args: IntrinsicArgs,
}

pub const INTRINSICS: &[Intrinsic] = &[
    Intrinsic {
        name: "mut",
        args: IntrinsicArgs::Opaque,
    },
    Intrinsic {
        name: "pub",
        args: IntrinsicArgs::Opaque,
    },
    Intrinsic {
        name: "packed",
        args: IntrinsicArgs::Opaque,
    },
    Intrinsic {
        name: "align",
        args: IntrinsicArgs::Exprs,
    },
    Intrinsic {
        name: "extern",
        args: IntrinsicArgs::Opaque,
    },
];

pub fn intrinsic(name: &str) -> Option<&'static Intrinsic> {
    INTRINSICS.iter().find(|intrinsic| intrinsic.name == name)
}

pub fn is_reserved(name: &str) -> bool {
    intrinsic(name).is_some()
}
