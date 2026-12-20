//! Finalized-resource intrinsics (`cinch.runtime.managed*`, `owned*`):
//! the runtime core of `Managed a`, `LocalManaged a`, and `Owned a`.
//!
//! Each type is an opaque, single-word builtin whose runtime value is a
//! `KIND_FINALIZED` block holding a 1-argument reclaimer closure and the
//! managed payload. The checker tracks the payload representation class `a`
//! (`Obj`, `TObj`, or `Raw`) so the block's counted mask and reference-count
//! operations stay exact across separate compilation.
use crate::core::Class;
use crate::types::{EffRow, Mult, RowTail, Ty};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ManagedOp {
    /// `a -> (a -> Unit) -> Managed a`
    New,
    /// `a -> (a -> Unit) -> LocalManaged a`
    LocalNew,
    /// `a %1 -> (a -> Unit) -> Owned a`
    OwnedNew,
    /// `Ref r (Managed a) -> Ref r a`
    Borrow,
    /// `Ref r (LocalManaged a) -> Ref r a`
    LocalBorrow,
    /// `Ref r (Owned a) -> Ref r a`
    OwnedBorrow,
    /// `Mut r (Owned a) -> (Mut r a -> [..e] b) -> [..e] b`
    WithMut,
    /// `Owned a %1 -> a`
    IntoRaw,
    /// `a -> Unit`: zero-instruction Perceus FFI keep-alive barrier.
    KeepAlive,
}

impl ManagedOp {
    pub const ALL: [Self; 9] = [
        Self::New,
        Self::LocalNew,
        Self::OwnedNew,
        Self::Borrow,
        Self::LocalBorrow,
        Self::OwnedBorrow,
        Self::WithMut,
        Self::IntoRaw,
        Self::KeepAlive,
    ];

    /// The operation part of the intrinsic symbol (`cinch.runtime.<name>`).
    pub fn name(self) -> &'static str {
        match self {
            Self::New => "managedNew",
            Self::LocalNew => "localManagedNew",
            Self::OwnedNew => "ownedNew",
            Self::Borrow => "managedBorrow",
            Self::LocalBorrow => "localManagedBorrow",
            Self::OwnedBorrow => "ownedBorrow",
            Self::WithMut => "ownedWithMut",
            Self::IntoRaw => "ownedIntoRaw",
            Self::KeepAlive => "keepAlive",
        }
    }

    /// The type parameters of the checked signature, in class-vector order.
    pub fn params(self) -> Vec<String> {
        match self {
            Self::WithMut => vec!["a".into(), "b".into()],
            _ => vec!["a".into()],
        }
    }

    /// Region parameters of the checked signature.
    pub fn region_params(self) -> Vec<String> {
        match self {
            Self::Borrow | Self::LocalBorrow | Self::OwnedBorrow => vec!["r".into()],
            Self::WithMut => vec!["r".into(), "s".into()],
            _ => Vec::new(),
        }
    }

    /// Row parameters of the checked signature.
    pub fn row_params(self) -> Vec<String> {
        match self {
            Self::WithMut => vec!["e".into()],
            _ => Vec::new(),
        }
    }

    fn open_row(name: &str) -> EffRow {
        EffRow { labels: Vec::new(), tail: RowTail::Rigid(name.to_string().into()) }
    }

    fn managed(a: Ty) -> Ty {
        Ty::Adt("Managed".into(), vec![a])
    }

    fn local_managed(a: Ty) -> Ty {
        Ty::Adt("LocalManaged".into(), vec![a])
    }

    fn owned(a: Ty) -> Ty {
        Ty::Adt("Owned".into(), vec![a])
    }

    fn reclaim(a: Ty) -> Ty {
        Ty::fun(a, Ty::Unit)
    }

    pub fn sig(self) -> (Vec<Ty>, Ty) {
        let a = Ty::Param("a".into());
        let b = Ty::Param("b".into());
        let r: crate::intern::Interned = "r".into();
        match self {
            Self::New => (vec![a.clone(), Self::reclaim(a.clone())], Self::managed(a)),
            Self::LocalNew => (
                vec![a.clone(), Self::reclaim(a.clone())],
                Self::local_managed(a),
            ),
            Self::OwnedNew => (vec![a.clone(), Self::reclaim(a.clone())], Self::owned(a)),
            Self::Borrow => (
                vec![Ty::Ref(r.clone(), Box::new(Self::managed(a.clone())))],
                Ty::Ref(r, Box::new(a)),
            ),
            Self::LocalBorrow => (
                vec![Ty::Ref(r.clone(), Box::new(Self::local_managed(a.clone())))],
                Ty::Ref(r, Box::new(a)),
            ),
            Self::OwnedBorrow => (
                vec![Ty::Ref(r.clone(), Box::new(Self::owned(a.clone())))],
                Ty::Ref(r, Box::new(a)),
            ),
            Self::WithMut => {
                let s: crate::intern::Interned = "s".into();
                let cell = Ty::Mut(r, Box::new(Self::owned(a.clone())));
                let callback = Ty::fun_eff(
                    Ty::Mut(s, Box::new(a)),
                    Self::open_row("e"),
                    b.clone(),
                );
                (vec![cell, callback], b)
            }
            Self::IntoRaw => (vec![Self::owned(a.clone())], a),
            Self::KeepAlive => (vec![a], Ty::Unit),
        }
    }

    /// Whether the primitive transfers ownership of argument `i` to the
    /// runtime. Unconsumed counted arguments are lent (borrow inference) in
    /// closed programs and dropped by the owned wrapper otherwise.
    pub fn consumes(self, i: usize) -> bool {
        match self {
            Self::New | Self::LocalNew | Self::OwnedNew => i == 0 || i == 1,
            Self::WithMut => i == 1,
            Self::IntoRaw => i == 0,
            Self::Borrow | Self::LocalBorrow | Self::OwnedBorrow | Self::KeepAlive => false,
        }
    }

    /// Whether a class specialization uses a `Wide` or value payload ABI the
    /// finalized block cannot hold in one word.
    pub fn refusals(self, classes: [Class; 2]) -> Option<&'static str> {
        let used = match self {
            Self::WithMut => &classes[..2],
            _ => &classes[..1],
        };
        for c in used {
            if c.is_val() {
                return Some("an unboxed `#[repr(value)]`/`FixedArray` value in a managed resource (`Boxed` required)");
            }
            if *c == Class::Wide {
                return Some("an `I128`/`U128` value in a managed resource");
            }
        }
        None
    }
}

/// The runtime externs the emitted units call, as module declarations.
pub const DECLARES: [&str; 4] = [
    "declare i64 @cinch_finalized_new(i64, i64, i64)",
    "declare i64 @cinch_finalized_borrow(i64, i64)",
    "declare i64 @cinch_finalized_owned_with_mut(i64, i64, i64)",
    "declare i64 @cinch_finalized_into_raw(i64)",
];

/// Whether a class carries a reference count in the finalized block's mask.
pub fn counted(class: Class) -> bool {
    matches!(class, Class::Obj | Class::TObj)
}

/// The 0/1 flag the runtime companion function takes for a payload class.
pub fn counted_flag(class: Class) -> u8 {
    u8::from(counted(class))
}

/// Whether `op`'s signature carries a `%1` arrow on an argument.
pub fn linear_arg(op: ManagedOp, position: usize) -> bool {
    match op {
        ManagedOp::OwnedNew | ManagedOp::IntoRaw => position == 0,
        _ => false,
    }
}

/// The multiplicity `op` puts on the arrow before `position`.
pub fn arg_mult(op: ManagedOp, position: usize) -> Mult {
    if linear_arg(op, position) {
        Mult::One
    } else {
        Mult::Many
    }
}
