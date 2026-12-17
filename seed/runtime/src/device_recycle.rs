//! Device buffers a context has released, kept so the next launch of the same
//! shape writes into resident pages.
//!
//! A fresh GPU buffer is zero-fill on demand: a kernel writing a new 16 MiB
//! output pays for about a thousand page faults inside the launch, which on
//! Apple silicon is most of a three-step 2048x2048 stencil. A recycled buffer
//! pays for none. Futhark's device backends keep the same kind of free list.
//!
//! Recycled contents are stale, so only allocation paths whose caller
//! overwrites the whole buffer may take from a [`Recycler`].

use std::ffi::c_void;
use std::sync::{Mutex, MutexGuard};

const MAX_BUFFERS: usize = 8;
const MAX_BYTES: usize = 512 << 20;

struct Entry {
    owner: usize,
    bytes: usize,
    buf: *mut c_void,
}

// The handles are device objects that their APIs allow on any thread.
unsafe impl Send for Entry {}

struct Pool {
    /// Contexts that are open. A buffer outliving its context is released.
    open: Vec<usize>,
    /// Oldest first.
    free: Vec<Entry>,
}

/// One free list per device API; `owner` names the context a buffer belongs to.
pub struct Recycler {
    release: unsafe fn(*mut c_void),
    pool: Mutex<Pool>,
}

impl Recycler {
    pub const fn new(release: unsafe fn(*mut c_void)) -> Self {
        Self { release, pool: Mutex::new(Pool { open: Vec::new(), free: Vec::new() }) }
    }

    fn pool(&self) -> MutexGuard<'_, Pool> {
        self.pool.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn release_all(&self, bufs: Vec<*mut c_void>) {
        for b in bufs {
            unsafe { (self.release)(b) };
        }
    }

    pub fn open(&self, owner: usize) {
        self.pool().open.push(owner);
    }

    /// Release everything `owner` has parked and stop accepting its buffers.
    pub fn close(&self, owner: usize) {
        let dead = {
            let mut p = self.pool();
            p.open.retain(|&o| o != owner);
            let (dead, live): (Vec<Entry>, Vec<Entry>) =
                std::mem::take(&mut p.free).into_iter().partition(|e| e.owner == owner);
            p.free = live;
            dead
        };
        self.release_all(dead.into_iter().map(|e| e.buf).collect());
    }

    /// The most recently released buffer of exactly `bytes` bytes, if any.
    pub fn take(&self, owner: usize, bytes: usize) -> Option<*mut c_void> {
        let mut p = self.pool();
        let at = p.free.iter().rposition(|e| e.owner == owner && e.bytes == bytes)?;
        Some(p.free.remove(at).buf)
    }

    /// Park `buf` for reuse, or release it when its context is closed or the
    /// free list is over budget.
    pub fn give(&self, owner: usize, bytes: usize, buf: *mut c_void) {
        let mut evicted = Vec::new();
        {
            let mut p = self.pool();
            if bytes > MAX_BYTES || !p.open.contains(&owner) {
                evicted.push(buf);
            } else {
                p.free.push(Entry { owner, bytes, buf });
                while p.free.len() > MAX_BUFFERS
                    || p.free.iter().map(|e| e.bytes).sum::<usize>() > MAX_BYTES
                {
                    evicted.push(p.free.remove(0).buf);
                }
            }
        }
        self.release_all(evicted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static RELEASED: AtomicUsize = AtomicUsize::new(0);

    unsafe fn count_release(_: *mut c_void) {
        RELEASED.fetch_add(1, Ordering::SeqCst);
    }

    fn handle(n: usize) -> *mut c_void {
        n as *mut c_void
    }

    #[test]
    fn reuses_by_owner_and_size_and_releases_the_rest() {
        let r = Recycler::new(count_release);
        r.open(1);
        r.give(1, 64, handle(10));
        r.give(1, 64, handle(11));
        r.give(1, 128, handle(12));
        // Another owner, another size: no match.
        assert_eq!(r.take(2, 64), None);
        assert_eq!(r.take(1, 32), None);
        // Most recent first, then the older one, then nothing.
        assert_eq!(r.take(1, 64), Some(handle(11)));
        assert_eq!(r.take(1, 64), Some(handle(10)));
        assert_eq!(r.take(1, 64), None);

        let before = RELEASED.load(Ordering::SeqCst);
        // A closed or never-opened owner's buffer is released at once.
        r.give(7, 64, handle(13));
        assert_eq!(RELEASED.load(Ordering::SeqCst), before + 1);
        // Closing releases what the owner parked (the 128-byte buffer).
        r.close(1);
        assert_eq!(RELEASED.load(Ordering::SeqCst), before + 2);
        r.give(1, 64, handle(14));
        assert_eq!(RELEASED.load(Ordering::SeqCst), before + 3);
        assert_eq!(r.take(1, 64), None);
    }

    #[test]
    fn evicts_oldest_past_the_buffer_budget() {
        let r = Recycler::new(count_release);
        r.open(1);
        for i in 0..MAX_BUFFERS + 2 {
            r.give(1, 16, handle(100 + i));
        }
        // The two oldest went; the newest MAX_BUFFERS remain, newest first.
        for i in (2..MAX_BUFFERS + 2).rev() {
            assert_eq!(r.take(1, 16), Some(handle(100 + i)));
        }
        assert_eq!(r.take(1, 16), None);
        // Oversized buffers are never parked.
        r.give(1, MAX_BYTES + 1, handle(999));
        assert_eq!(r.take(1, MAX_BYTES + 1), None);
    }
}
