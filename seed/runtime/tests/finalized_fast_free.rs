//! A finalized block whose last reference is dropped on the thread that
//! allocated it, with the small heap's fast free available, runs its
//! reclaimer and releases the reclaimer and the payload. One test in a
//! process of its own: an arena, pool or allocator hook installed by
//! another test switches the fast free off for the whole process, and the
//! release would then take the path that already finalizes.

use std::sync::atomic::{AtomicUsize, Ordering};

use cinchruntime::abi::cinch_free;
use cinchruntime::block::{self, KIND_CLOSURE};
use cinchruntime::finalized::cinch_finalized_new;
use cinchruntime::rc::cinch_drop;

static CALLS: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn reclaim(closure: i64, _argc: i64, argv: *mut i64) -> i64 {
    unsafe {
        cinch_drop(*argv);
        cinch_drop(closure);
    }
    CALLS.fetch_add(1, Ordering::SeqCst);
    0
}

/// A finalized block over a one-word payload, with a one-argument
/// reclaimer, all three small shaped blocks.
fn resource() -> i64 {
    unsafe {
        let stub = block::allocate_shaped(24, KIND_CLOSURE, block::shape_field(0, 0), false);
        stub.cast::<[i64; 3]>().write([reclaim as *const () as usize as i64, 1, 0]);
        let payload = block::allocate_ctor(8, block::shape_field(0, 0), true);
        cinch_finalized_new(stub as usize as i64, payload as usize as i64, 1)
    }
}

#[test]
fn a_last_reference_released_on_its_own_thread_runs_the_reclaimer() {
    let live = cinchruntime::heap::live_blocks();

    // The finalized block is the root of the release.
    unsafe { cinch_drop(resource()) };
    assert_eq!(CALLS.load(Ordering::SeqCst), 1, "released as a root");

    // The finalized block is a field of a constructor being released.
    unsafe {
        let holder = block::allocate_ctor(16, block::shape_field(0, 0b01), false);
        holder.cast::<[i64; 2]>().write([resource(), 1]);
        cinch_drop(holder as usize as i64);
    }
    assert_eq!(CALLS.load(Ordering::SeqCst), 2, "released as a field");

    // The raw release of a block whose count reached zero.
    unsafe { cinch_free(resource()) };
    assert_eq!(CALLS.load(Ordering::SeqCst), 3, "released by cinch_free");

    // Each reclaimer released its closure and payload.
    assert_eq!(cinchruntime::heap::live_blocks(), live, "blocks left live");
}
