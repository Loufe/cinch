//! Emission of the finalized-resource primitive units (`crate::managed`).
//!
//! The runtime companion (`seed/runtime/src/finalized.rs`) owns the
//! `KIND_FINALIZED` block layout; these stubs only pass the payload's
//! statically-knowable counted flag and return the owned word.
use super::*;
use crate::managed::{counted, ManagedOp};

pub(super) fn emit(b: &mut Builder, reg: &Registry, op: ManagedOp, classes: [Class; 2]) {
    let payload = frame_class(classes[0]);
    let flag = counted(payload) as i64;
    match op {
        ManagedOp::New | ManagedOp::LocalNew | ManagedOp::OwnedNew => {
            // Argument order in the signature is payload then reclaimer.
            let out = rt_call(
                b,
                "cinch_finalized_new",
                &[
                    "i64 %p1".to_string(),
                    "i64 %p0".to_string(),
                    format!("i64 {flag}"),
                ],
            );
            let _ = reg;
            ret(b, &out);
        }
        ManagedOp::Borrow | ManagedOp::LocalBorrow | ManagedOp::OwnedBorrow => {
            let out = rt_call(
                b,
                "cinch_finalized_borrow",
                &["i64 %p0".to_string(), format!("i64 {flag}")],
            );
            ret(b, &out);
        }
        ManagedOp::WithMut => {
            let out = rt_call(
                b,
                "cinch_finalized_owned_with_mut",
                &[
                    "i64 %p0".to_string(),
                    "i64 %p1".to_string(),
                    format!("i64 {flag}"),
                ],
            );
            ret(b, &out);
        }
        ManagedOp::IntoRaw => {
            let out = rt_call(b, "cinch_finalized_into_raw", &["i64 %p0".to_string()]);
            ret(b, &out);
        }
        ManagedOp::KeepAlive => {
            let _ = (reg, flag);
            ret(b, "0");
        }
    }
}
