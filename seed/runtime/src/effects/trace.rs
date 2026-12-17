//! Cold abort path. Sites borrow compiler-emitted strings. Dynamic segments
//! own one reference each and travel with the fiber, outside the frequently
//! copied EffectState. Only observing a trace builds the frame list.
use super::{EFFECTS, YIELD_ABORT};
use crate::block::{allocate_ctor, ctor_tag_of, shape_field};
use crate::rc::{cinch_drop, cinch_dup};
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Frame {
    Site { name: i64, line: i64, column: i64 },
    Cleanup { name: i64, line: i64, column: i64 },
    Repeat { period: usize, omitted: i64 },
    // Distinct captures are never interchangeable, even at the same site.
    Dynamic(usize),
}

const MAX_PERIOD: usize = 8;

struct Segment(i64);

impl Segment {
    fn retain(&self) -> Self {
        unsafe { cinch_dup(self.0) };
        Self(self.0)
    }

    fn into_word(self) -> i64 {
        std::mem::ManuallyDrop::new(self).0
    }
}

impl Drop for Segment {
    fn drop(&mut self) {
        unsafe { cinch_drop(self.0) };
    }
}

#[derive(Default)]
pub(crate) struct TraceState {
    frames: Vec<Frame>,
    dynamic: Vec<Segment>,
    active: Vec<Segment>,
    cause: Option<Segment>,
    observed: bool,
    forwarding: bool,
    skip_dispatch: bool,
}

impl TraceState {
    fn clear_pending(&mut self) {
        self.frames.clear();
        self.dynamic.clear();
        self.cause = None;
    }

    fn append_segment(&mut self, segment: Segment) {
        self.frames.push(Frame::Dynamic(self.dynamic.len()));
        self.dynamic.push(segment);
    }

    fn push_site(&mut self, frame: Frame) {
        self.frames.push(frame);
        let len = self.frames.len();
        for period in 1..=MAX_PERIOD.min(len / 2) {
            let start = len - 2 * period;
            let (prefix, pair) = self.frames.split_at(start);
            if pair[0] != pair[period] || pair[..period] != pair[period..] {
                continue;
            }
            if let Some(Frame::Repeat { period: p, omitted }) = prefix.last() {
                if *p == period {
                    self.frames[start - 1] = Frame::Repeat { period, omitted: omitted + 1 };
                    self.frames.truncate(len - period);
                    return;
                }
            }
            // Observe at least a full window of matching offsets before
            // committing: AAA inside the mutual cycle AAAB is not a run.
            let cycles = 3.max(1 + MAX_PERIOD.div_ceil(period));
            let Some(first) = len.checked_sub(cycles * period) else { continue };
            let run = &self.frames[first..];
            if run.iter().any(|f| matches!(f, Frame::Repeat { .. }))
                || run[period..] != run[..run.len() - period]
            {
                continue;
            }
            // Leave the innermost and outermost cycles in unwind order.
            let marker = first + period;
            self.frames[marker] = Frame::Repeat { period, omitted: (cycles - 2) as i64 };
            self.frames.copy_within(len - period..len, marker + 1);
            self.frames.truncate(marker + 1 + period);
            return;
        }
    }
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
        state.observed = false;
        if !state.skip_dispatch {
            state.clear_pending();
            state.cause = state.active.last().map(Segment::retain);
        }
    });
}

/// The cold exit of a compiler-generated try thunk marks its own prompt,
/// not an unrelated outer handler that an unmatched abort passes through.
#[unsafe(no_mangle)]
pub extern "C" fn cinch_ev_trace_prompt() -> i64 {
    let effects = EFFECTS.get();
    if effects.yielding == YIELD_ABORT && !effects.ev_head.is_null()
        && unsafe { (*effects.ev_head).marker } == effects.yield_marker
    {
        TRACE.with_borrow_mut(|state| state.observed = true);
    }
    0
}

pub(super) fn finish_dispatch() {
    TRACE.with_borrow_mut(|state| {
        if !std::mem::take(&mut state.observed) {
            state.clear_pending();
        }
    });
}

/// # Safety
/// `segment` transfers one owned `Cause` to the matched arm's dynamic scope.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cinch_ev_enter_cause(segment: i64) -> i64 {
    TRACE.with_borrow_mut(|state| state.active.push(Segment(segment)));
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn cinch_ev_leave_cause() -> i64 {
    TRACE.with_borrow_mut(|state| state.active.pop().expect("unbalanced catch scope"));
    0
}

/// # Safety
/// `segment` transfers one owned `Metadata` from a cold unwind edge.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cinch_ev_attach(segment: i64) -> i64 {
    let owned = Segment(segment);
    if EFFECTS.get().yielding == YIELD_ABORT {
        TRACE.with_borrow_mut(|state| state.append_segment(owned));
    }
    0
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
                state.push_site(Frame::Site {
                    name: meta.name as usize as i64,
                    line: i64::from(meta.line),
                    column: i64::from(meta.column),
                });
            }
        });
    }
    0
}

/// Only the unwind edge calls this, after the disposer has returned.
/// Unlike a synthetic partial rethrow, an actual close is never skipped.
///
/// # Safety
/// `table` and `site` have the same contract as `cinch_ev_trace_index`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cinch_ev_cleanup_index(table: *const CallSiteMeta, site: u32) -> i64 {
    if EFFECTS.get().yielding == YIELD_ABORT {
        let meta = unsafe { &*table.add(site as usize) };
        TRACE.with_borrow_mut(|state| {
            state.push_site(Frame::Cleanup {
                name: meta.name as usize as i64,
                line: i64::from(meta.line),
                column: i64::from(meta.column),
            });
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
        if let Some(cause) = state.cause.take() {
            list = ctor(shape_field(1, 3), [cause.into_word(), list]);
        }
        let TraceState { frames, dynamic, .. } = state;
        for frame in frames.drain(..).rev() {
            let segment = match frame {
                Frame::Site { name, line, column } => ctor(shape_field(0, 1), [name, line, column]),
                Frame::Repeat { period, omitted } => ctor(shape_field(1, 0), [period as i64, omitted]),
                Frame::Cleanup { name, line, column } => ctor(shape_field(2, 1), [name, line, column]),
                Frame::Dynamic(index) => {
                    debug_assert_eq!(index + 1, dynamic.len());
                    dynamic.pop().unwrap().into_word()
                }
            };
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
        state.clear_pending();
        let mut list = *(trace as usize as *const i64) as usize as *const i64;
        while ctor_tag_of(list.cast()) == 1 {
            let fields = *list as usize as *const i64;
            match ctor_tag_of(fields.cast()) {
                0 => state.frames.push(Frame::Site { name: *fields, line: *fields.add(1), column: *fields.add(2) }),
                1 => state.frames.push(Frame::Repeat { period: *fields as usize, omitted: *fields.add(1) }),
                2 => state.frames.push(Frame::Cleanup { name: *fields, line: *fields.add(1), column: *fields.add(2) }),
                3 => {
                    cinch_dup(*list);
                    state.append_segment(Segment(*list));
                }
                4 => {
                    // Forwarded callers belong before the cause, just as on
                    // the initial unwind. Keep it separate until take_trace.
                    cinch_dup(*list);
                    state.cause = Some(Segment(*list));
                }
                _ => unreachable!("unknown trace segment"),
            }
            list = *list.add(1) as usize as *const i64;
        }
        state.forwarding = true;
    });
    unsafe { cinch_drop(trace) };
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(line: i64) -> Frame {
        Frame::Site { name: 1, line, column: 1 }
    }

    #[test]
    fn translated_cause_and_metadata_survive_forwarding_and_release_on_discard() {
        use super::super::{cinch_ev_abort, cinch_ev_pop, cinch_ev_push, cinch_ev_take_yield_arg};
        use crate::block::{rc, read_header};
        let _heavy = crate::heap::TEST_HEAVY.lock().unwrap_or_else(|e| e.into_inner());
        let count = |word: i64| rc(unsafe { read_header(word as usize as *const u8) });
        let mut entry = std::mem::MaybeUninit::uninit();
        unsafe {
            let marker = cinch_ev_push(entry.as_mut_ptr(), 77, 0, 1);
            let cause = ctor(shape_field(4, 0), [7, 9]);
            let meta = ctor(shape_field(3, 0), [8]);
            cinch_dup(cause);
            cinch_dup(meta);
            cinch_ev_enter_cause(cause);
            cinch_ev_abort(marker, 0, 42);
            cinch_ev_attach(meta);
            cinch_ev_leave_cause();
            cinch_ev_trace_prompt();
            assert_eq!(cinch_ev_take_yield_arg(), 42);
            let trace = cinch_ev_take_trace();
            let first = *(trace as *const *const i64);
            assert_eq!(*first, meta);
            assert_eq!(*(*first.add(1) as *const i64), cause);
            cinch_ev_restore_trace(trace);
            cinch_ev_abort(marker, 0, 43);
            // The test and the forwarded trace each own one reference.
            assert_eq!(count(meta), 2);
            assert_eq!(count(cause), 2);
            // A plain effect handler does not request the forwarded trace.
            assert_eq!(cinch_ev_take_yield_arg(), 43);
            assert_eq!(count(meta), 1);
            assert_eq!(count(cause), 1);
            cinch_drop(meta);
            cinch_drop(cause);
            cinch_ev_pop(entry.as_mut_ptr());
        }
    }

    #[test]
    fn folds_each_period_without_losing_endpoints_or_partial_cycles() {
        for period in 1..=MAX_PERIOD {
            let mut state = TraceState::default();
            let cycle: Vec<_> = (1..=period as i64).map(site).collect();
            state.push_site(site(0));
            for _ in 0..1000 {
                for &frame in &cycle {
                    state.push_site(frame);
                    assert!(state.frames.len() <= 1 + 3 * MAX_PERIOD);
                }
            }
            for &frame in &cycle[..period - 1] {
                state.push_site(frame);
            }
            state.push_site(site(99));
            let mut expected = vec![site(0)];
            expected.extend_from_slice(&cycle);
            expected.push(Frame::Repeat { period, omitted: 998 });
            expected.extend_from_slice(&cycle);
            expected.extend_from_slice(&cycle[..period - 1]);
            expected.push(site(99));
            assert_eq!(state.frames, expected);
        }
    }

    #[test]
    fn short_runs_inside_a_cycle_do_not_split_it() {
        let mut state = TraceState::default();
        for _ in 0..20 {
            for n in [1, 1, 1, 2] {
                state.push_site(site(n));
            }
        }
        assert_eq!(state.frames[4], Frame::Repeat { period: 4, omitted: 18 });
        assert_eq!(state.frames.len(), 9);
    }
}
