//! Cold abort path. Frames borrow immutable, compiler-emitted String
//! constants. Only a catch that inspects or forwards the trace needs Cinch
//! heap objects. Keep the buffer out of the frequently copied EffectState.
use super::{EFFECTS, YIELD_ABORT};
use crate::block::{allocate_ctor, ctor_tag_of, shape_field};
use crate::rc::cinch_drop;
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Frame {
    Site { name: i64, line: i64, column: i64 },
    Cleanup { name: i64, line: i64, column: i64 },
    Repeat { period: usize, omitted: i64 },
}

const MAX_PERIOD: usize = 8;

#[derive(Default)]
pub(crate) struct TraceState {
    frames: Vec<Frame>,
    forwarding: bool,
    skip_dispatch: bool,
}

impl TraceState {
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
        for frame in state.frames.drain(..).rev() {
            let segment = match frame {
                Frame::Site { name, line, column } => ctor(shape_field(0, 1), [name, line, column]),
                Frame::Repeat { period, omitted } => ctor(shape_field(1, 0), [period as i64, omitted]),
                Frame::Cleanup { name, line, column } => ctor(shape_field(2, 1), [name, line, column]),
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
        state.frames.clear();
        let mut list = *(trace as usize as *const i64) as usize as *const i64;
        while ctor_tag_of(list.cast()) == 1 {
            let fields = *list as usize as *const i64;
            state.frames.push(match ctor_tag_of(fields.cast()) {
                0 => Frame::Site { name: *fields, line: *fields.add(1), column: *fields.add(2) },
                1 => Frame::Repeat { period: *fields as usize, omitted: *fields.add(1) },
                2 => Frame::Cleanup { name: *fields, line: *fields.add(1), column: *fields.add(2) },
                _ => unreachable!("unknown trace segment"),
            });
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
