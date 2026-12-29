//! Reference gate: logical admission is serialized with revocation.
//! A permit must live until all admitted work and continuations retire.
use crate::lease::{Binding, Lease};
use std::sync::{Condvar, Mutex};

struct State { lease: Lease, active: usize }
pub struct Gate { state: Mutex<State>, drained: Condvar }
pub struct Permit<'a> { gate: &'a Gate }

impl Gate {
    pub(crate) fn new(lease: Lease) -> Self {
        Self { state: Mutex::new(State { lease, active: 0 }), drained: Condvar::new() }
    }
    pub fn admit(&self, binding: &Binding, trusted_now: Option<u64>) -> Option<Permit<'_>> {
        let mut state = self.state.lock().ok()?;
        if !state.lease.permits(binding, trusted_now) { return None; }
        state.active = state.active.checked_add(1)?;
        Some(Permit { gate: self })
    }
    // Never call while holding a permit on this gate.
    // Poisoning is failure, not successful drain.
    pub fn revoke_and_drain(&self) -> Result<(), &'static str> {
        let mut state = self.state.lock().map_err(|_| "poisoned gate")?;
        state.lease.revoke();
        while state.active != 0 {
            state = self.drained.wait(state).map_err(|_| "poisoned gate")?;
        }
        Ok(())
    }
}
impl Drop for Permit<'_> {
    fn drop(&mut self) {
        // On poison the gate stays closed; wake waiters so they report failure.
        let mut state = match self.gate.state.lock() {
            Ok(s) => s,
            Err(e) => e.into_inner(),
        };
        state.active -= 1;
        if state.active == 0 { self.gate.drained.notify_all(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn binding() -> Binding {
        Binding { tenant: "a".into(), incarnation: 1, revision: 2,
                  artifact: [3;32], hardware_epoch: 4, policy_digest: [5;32], signing_key: [6;32] }
    }
    #[test] fn closed_after_revocation() {
        let b = binding();
        let gate = Gate::new(Lease::issue(b.clone(), 10));
        assert!(gate.admit(&b, Some(1)).is_some());
        gate.revoke_and_drain().unwrap();
        assert!(gate.admit(&b, Some(1)).is_none());
    }
    #[test] fn drain_waits_for_active_permit() {
        let b = binding();
        let gate = Gate::new(Lease::issue(b.clone(), 10));
        let permit = gate.admit(&b, Some(1)).unwrap();
        std::thread::scope(|s| {
            let (tx, rx) = std::sync::mpsc::channel();
            let g = &gate;
            s.spawn(move || { tx.send(g.revoke_and_drain()).unwrap(); });
            // Observe revocation under the same lock, without timing assumptions.
            while gate.admit(&b, Some(1)).is_some() { std::thread::yield_now(); }
            assert!(rx.try_recv().is_err());
            drop(permit);
            assert_eq!(rx.recv().unwrap(), Ok(()));
        });
    }
}
