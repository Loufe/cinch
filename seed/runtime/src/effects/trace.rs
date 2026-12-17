//! Cold abort path. Frames borrow immutable, compiler-emitted String
//! constants. Only a catch that inspects or forwards the trace needs Cinch
//! heap objects. Keep the buffer out of the frequently copied EffectState.
use super::{EFFECTS, YIELD_ABORT};
use crate::block::{allocate_ctor, ctor_tag_of, shape_field};
use crate::rc::cinch_drop;
use std::cell::RefCell;

#[derive(Clone, Copy)]
struct Frame {
    name: i64,
    line: i64,
    column: i64,
}

#[derive(Default)]
pub(crate) struct TraceState {
    frames: Vec<Frame>,
    forwarding: bool,
    skip_dispatch: bool,
}

thread_local! {
    static TRACE: RefCell<TraceState> = RefCell::new(TraceState::default());
}

pub(crate) fn swap_trace(next: TraceState) -> TraceState {
    TRACE.replace(next)
}

pub(super) fn start_abort() {
    TRACE.with_borrow_mut(|state| {
        state.skip_dispatch = std::mem::take(&mut state.forwarding);
        if !state.skip_dispatch {
            state.frames.clear();
        }
    });
}

/// Per-unit LLVM `{ ptr, i32, i32 }`. Use a native pointer for the relocation
/// (also on wasm32), not an integer cast embedded in global data.
#[repr(C)]
pub struct CallSiteMeta {
    name: *const u8,
    line: u32,
    column: u32,
}

/// # Safety
/// `table` names the emitting unit's immutable site array. `site` is a
/// zero-based index into that array and the name is an immortal String.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cinch_ev_trace_index(table: *const CallSiteMeta, site: u32) -> i64 {
    if EFFECTS.get().yielding == YIELD_ABORT {
        TRACE.with_borrow_mut(|state| {
            if !std::mem::take(&mut state.skip_dispatch) {
                let meta = unsafe { &*table.add(site as usize) };
                state.frames.push(Frame {
                    name: meta.name as usize as i64,
                    line: i64::from(meta.line),
                    column: i64::from(meta.column),
                });
            }
        });
    }
    0
}

// Native ABI of effect/throw and data/core. The head of the list is the
// throw site, followed by callers in unwind order. Only the String field
// of a segment is counted; line and column are raw I64s.
fn ctor<const N: usize>(shape: u32, words: [i64; N]) -> i64 {
    unsafe {
        let fields = allocate_ctor(8 * N, shape, false).cast::<[i64; N]>();
        fields.write(words);
        fields as usize as i64
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn cinch_ev_take_trace() -> i64 {
    TRACE.with_borrow_mut(|state| {
        let mut list = ctor(shape_field(0, 0), []);
        for frame in state.frames.drain(..).rev() {
            let segment = ctor(shape_field(0, 1), [frame.name, frame.line, frame.column]);
            list = ctor(shape_field(1, 3), [segment, list]);
        }
        ctor(shape_field(0, 1), [list])
    })
}

/// A failed pattern resumes the original unwind, not a new exception at
/// the compiler-generated default clause. Guards can run nested handlers.
///
/// # Safety
/// `trace` is an owned, unchanged value produced by `cinch_ev_take_trace`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cinch_ev_restore_trace(trace: i64) -> i64 {
    TRACE.with_borrow_mut(|state| unsafe {
        state.frames.clear();
        let mut list = *(trace as usize as *const i64) as usize as *const i64;
        while ctor_tag_of(list.cast()) == 1 {
            let fields = *list as usize as *const i64;
            state.frames.push(Frame {
                name: *fields,
                line: *fields.add(1),
                column: *fields.add(2),
            });
            list = *list.add(1) as usize as *const i64;
        }
        state.forwarding = true;
    });
    unsafe { cinch_drop(trace) };
    0
}
