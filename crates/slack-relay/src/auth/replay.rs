//! Remembers accepted signatures for the length of the timestamp window, so a captured request
//! cannot be sent again. Bounded: when full of still-valid entries, new requests are refused
//! (fail closed) instead of forgetting old ones.

use std::collections::{HashSet, VecDeque};
use std::sync::Mutex;
use std::time::Duration;

use crate::error::RequestError;

#[derive(Debug)]
struct State {
    order: VecDeque<([u8; 32], u64)>,
    seen: HashSet<[u8; 32]>,
}

#[derive(Debug)]
pub(crate) struct ReplayGuard {
    capacity: usize,
    state: Mutex<State>,
}

impl ReplayGuard {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            capacity,
            state: Mutex::new(State {
                order: VecDeque::new(),
                seen: HashSet::new(),
            }),
        }
    }

    pub(super) fn check_and_record(
        &self,
        sig: [u8; 32],
        ts: u64,
        now: u64,
        window: Duration,
    ) -> Result<(), RequestError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| RequestError::Busy("replay_guard_poisoned"))?;
        let cutoff = now.saturating_sub(window.as_secs());
        while let Some(&(old_sig, old_ts)) = state.order.front() {
            if old_ts >= cutoff {
                break;
            }
            let _ = state.order.pop_front();
            let _ = state.seen.remove(&old_sig);
        }
        if state.seen.contains(&sig) {
            return Err(RequestError::Unauthorized("replayed"));
        }
        if state.order.len() >= self.capacity {
            return Err(RequestError::Busy("replay_cache_full"));
        }
        let _ = state.seen.insert(sig);
        state.order.push_back((sig, ts));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: Duration = Duration::from_secs(300);

    #[test]
    fn expires_and_bounds() {
        let g = ReplayGuard::new(2);
        assert!(g.check_and_record([1; 32], 1000, 1000, W).is_ok());
        assert!(g.check_and_record([2; 32], 1000, 1000, W).is_ok());
        assert_eq!(
            g.check_and_record([3; 32], 1000, 1000, W),
            Err(RequestError::Busy("replay_cache_full"))
        );
        // Entries older than the window are dropped.
        assert!(g.check_and_record([3; 32], 1400, 1400, W).is_ok());
        assert!(g.check_and_record([1; 32], 1400, 1400, W).is_ok());
    }
}
