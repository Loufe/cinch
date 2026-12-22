//! Cold abort path. Sites borrow compiler-emitted strings. Dynamic segments
//! own one reference each and travel with the fiber, outside the frequently
//! copied EffectState. Only observing a trace builds the frame list.
use super::{EFFECTS, YIELD_ABORT};
use crate::block::{allocate_ctor, ctor_tag_of, shape_field};
use crate::rc::{cinch_drop, cinch_dup};
use std::cell::RefCell;

// Specializations may emit separate constants for the same source name.
// Compare the backing bytes only on a pointer miss at equal coordinates.
#[derive(Clone, Copy, Debug, Eq)]
struct SiteName(i64);

impl PartialEq for SiteName {
    fn eq(&self, other: &Self) -> bool {
        if self.0 == other.0 { return true; }
        // Both words borrow immutable StrBuf constructors from site tables.
        // A relocation is native pointer sized even on wasm32.
        let backing = |name: Self| unsafe { *(name.0 as usize as *const usize) as i64 };
        unsafe { crate::abi::cinch_bytes_eq(backing(*self), backing(*other)) != 0 }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Frame {
    Site { line: i64, column: i64, name: SiteName },
    Cleanup { line: i64, column: i64, name: SiteName },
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
    suspended: Vec<PendingAbort>,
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

    // A tail loop owns its count in the worker frame. Append its two
    // endpoints only when the entire activation leaves through an abort.
    fn push_tail(&mut self, frame: Frame, trips: i64) {
        if trips <= 0 { return; }
        self.frames.push(frame);
        if trips > 2 {
            self.frames.push(Frame::Repeat { period: 1, omitted: trips - 2 });
        }
        if trips > 1 { self.frames.push(frame); }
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

/// A metadata expression or Direct cleanup can handle an internal throw. Suspend
/// the outer abort while evaluating it, leaving the evidence stack intact.
struct PendingAbort {
    marker: u64,
    slot: u64,
    arg: i64,
    trace: TraceState,
}

#[unsafe(no_mangle)]
pub extern "C" fn cinch_ev_begin_attachment() -> i64 {
    let mut effects = EFFECTS.get();
    if effects.yielding != YIELD_ABORT { return 0; }
    TRACE.with_borrow_mut(|state| {
        let mut stack = std::mem::take(&mut state.suspended);
        stack.push(PendingAbort {
            marker: std::mem::take(&mut effects.yield_marker),
            slot: std::mem::take(&mut effects.yield_slot),
            arg: std::mem::take(&mut effects.yield_arg),
            trace: std::mem::take(state),
        });
        state.suspended = stack;
    });
    effects.yielding = super::YIELD_NONE;
    EFFECTS.set(effects);
    1
}

/// # Safety
/// `segment` transfers one owned `Metadata` after a successful begin.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cinch_ev_attach(segment: i64) -> i64 {
    cinch_ev_end_cleanup();
    TRACE.with_borrow_mut(|state| state.append_segment(Segment(segment)));
    0
}

/// Restore the abort after the cold computation, before recording a receipt.
#[unsafe(no_mangle)]
pub extern "C" fn cinch_ev_end_cleanup() -> i64 {
    let mut effects = EFFECTS.get();
    TRACE.with_borrow_mut(|state| {
        let pending = state.suspended.pop().expect("no suspended abort");
        effects.yielding = YIELD_ABORT;
        effects.yield_marker = pending.marker;
        effects.yield_slot = pending.slot;
        effects.yield_arg = pending.arg;
        let stack = std::mem::take(&mut state.suspended);
        *state = pending.trace;
        state.suspended = stack;
    });
    EFFECTS.set(effects);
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
            // The matching prompt delimits the user's call chain. Forcing
            // its thunk can bubble once more through the handler adapter.
            if !state.observed && !std::mem::take(&mut state.skip_dispatch) {
                let meta = unsafe { &*table.add(site as usize) };
                state.push_site(Frame::Site {
                    name: SiteName(meta.name as usize as i64),
                    line: i64::from(meta.line),
                    column: i64::from(meta.column),
                });
            }
        });
    }
    0
}

/// # Safety
/// For a nonempty loop, the table and last site satisfy the same
/// lifetime and index bounds as `cinch_ev_trace_index`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cinch_ev_trace_tail(table: *const CallSiteMeta, site: u32, trips: i64) -> i64 {
    if trips > 0 && EFFECTS.get().yielding == YIELD_ABORT {
        let meta = unsafe { &*table.add(site as usize) };
        let frame = Frame::Site {
            name: SiteName(meta.name as usize as i64),
            line: i64::from(meta.line),
            column: i64::from(meta.column),
        };
        TRACE.with_borrow_mut(|state| state.push_tail(frame, trips));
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
                name: SiteName(meta.name as usize as i64),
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
                Frame::Site { name, line, column } => ctor(shape_field(0, 1), [name.0, line, column]),
                Frame::Repeat { period, omitted } => ctor(shape_field(1, 0), [period as i64, omitted]),
                Frame::Cleanup { name, line, column } => ctor(shape_field(2, 1), [name.0, line, column]),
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
                0 => state.frames.push(Frame::Site { name: SiteName(*fields), line: *fields.add(1), column: *fields.add(2) }),
                1 => state.frames.push(Frame::Repeat { period: *fields as usize, omitted: *fields.add(1) }),
                2 => state.frames.push(Frame::Cleanup { name: SiteName(*fields), line: *fields.add(1), column: *fields.add(2) }),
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
        Frame::Site { name: SiteName(1), line, column: 1 }
    }

    #[test]
    fn tail_trips_preserve_endpoints_and_stay_local_to_the_activation() {
        let mut trace = TraceState::default();
        trace.push_tail(site(1), 0);
        trace.push_tail(site(2), 1);
        trace.push_tail(site(3), 2);
        trace.push_tail(site(4), 1_000_000);
        assert_eq!(trace.frames, [
            site(2), site(3), site(3), site(4),
            Frame::Repeat { period: 1, omitted: 999_998 }, site(4),
        ]);
    }

    #[test]
    fn cleanup_suspends_only_aborts_and_restores_the_original_payload() {
        use super::super::{cinch_ev_abort, cinch_ev_is_yielding, cinch_ev_take_yield_arg};
        assert_eq!(cinch_ev_begin_attachment(), 0);
        cinch_ev_abort(7, 0, 42);
        assert_eq!(cinch_ev_begin_attachment(), 1);
        assert_eq!(cinch_ev_is_yielding(), 0);
        cinch_ev_abort(8, 0, 11);
        assert_eq!(cinch_ev_take_yield_arg(), 11);
        cinch_ev_end_cleanup();
        assert_eq!(EFFECTS.get().yield_marker, 7);
        assert_eq!(cinch_ev_take_yield_arg(), 42);
        assert_eq!(cinch_ev_is_yielding(), 0);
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
            assert_eq!(cinch_ev_begin_attachment(), 0);
            cinch_ev_abort(marker, 0, 42);
            assert_eq!(cinch_ev_begin_attachment(), 1);
            cinch_ev_abort(marker, 0, 11);
            assert_eq!(cinch_ev_take_yield_arg(), 11);
            cinch_ev_attach(meta);
            cinch_ev_leave_cause();
            cinch_ev_trace_prompt();
            let adapter = CallSiteMeta { name: std::ptr::null(), line: 42, column: 1 };
            cinch_ev_trace_index(&adapter, 0);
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
    fn distinct_constant_copies_of_one_source_site_fold_together() {
        let _heavy = crate::heap::TEST_HEAVY.lock().unwrap_or_else(|e| e.into_inner());
        let name = |bytes: &[u8]| {
            let buf = unsafe { crate::abi::cinch_bytes_from_data(bytes.as_ptr(), bytes.len() as i64) };
            SiteName(ctor(shape_field(0, 1), [buf]))
        };
        let original = name(b"Main.ping");
        let worker = name(b"Main.ping");
        let other = name(b"Main.pong");
        assert_ne!(original.0, worker.0);
        let frame = |name| Frame::Site { line: 12, column: 8, name };
        let mut state = TraceState::default();
        for _ in 0..19 { state.push_site(frame(original)); }
        state.push_site(frame(worker));
        state.push_site(frame(other));
        assert_eq!(state.frames, [frame(original), Frame::Repeat { period: 1, omitted: 18 }, frame(worker), frame(other)]);
        for word in [original, worker, other] { unsafe { cinch_drop(word.0) }; }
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
