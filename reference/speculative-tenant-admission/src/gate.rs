//! Reference gate: logical admission is serialized with revocation.
//! A permit must live until all admitted work and continuations retire.
use crate::lease::{Binding, Lease};
use std::sync::{Condvar, Mutex};

struct State { lease: Lease, active: usize }
pub struct Gate<'a> { state: Mutex<State>, drained: Condvar, authority: &'a crate::durable_anchor::DurableAnchor }
pub struct Permit<'a, 'authority> { gate: &'a Gate<'authority> }

impl<'authority> Gate<'authority> {
    pub(crate) fn new(lease: Lease, authority: &'authority crate::durable_anchor::DurableAnchor) -> Self {
        Self { state: Mutex::new(State { lease, active: 0 }), drained: Condvar::new(), authority }
    }
    #[cfg(test)]
    fn admit_unchecked(&self, binding: &Binding, trusted_now: Option<u64>) -> Option<Permit<'_, 'authority>> {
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
impl Drop for Permit<'_, '_> {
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
        let authority = crate::durable_anchor::DurableAnchor::open(std::path::Path::new(":memory:")).unwrap();
        let gate = Gate::new(Lease::issue(b.clone(), 10), &authority);
        assert!(gate.admit_unchecked(&b, Some(1)).is_some());
        gate.revoke_and_drain().unwrap();
        assert!(gate.admit_unchecked(&b, Some(1)).is_none());
    }
    #[test] fn drain_waits_for_active_permit() {
        let b = binding();
        let authority = crate::durable_anchor::DurableAnchor::open(std::path::Path::new(":memory:")).unwrap();
        let gate = Gate::new(Lease::issue(b.clone(), 10), &authority);
        let permit = gate.admit_unchecked(&b, Some(1)).unwrap();
        std::thread::scope(|s| {
            let (tx, rx) = std::sync::mpsc::channel();
            let g = &gate;
            s.spawn(move || { tx.send(g.revoke_and_drain()).unwrap(); });
            // Observe revocation under the same lock, without timing assumptions.
            while gate.admit_unchecked(&b, Some(1)).is_some() { std::thread::yield_now(); }
            assert!(rx.try_recv().is_err());
            drop(permit);
            assert_eq!(rx.recv().unwrap(), Ok(()));
        });
    }
}

impl<'authority> Gate<'authority> {
    /// Reference snapshot admission. Authority changes after the query still
    /// require coordinated dispatch fencing. Never expose this to guest code.
    pub(crate) fn admit_current(&self,
        binding:&Binding, trusted_now:Option<u64>)->Option<Permit<'_, 'authority>> {
        let mut state=self.state.lock().ok()?;
        if !state.lease.permits(binding,trusted_now) {return None;}
        if self.authority.check_binding(binding).is_err() {
            state.lease.revoke();
            return None;
        }
        state.active=state.active.checked_add(1)?;
        Some(Permit{gate:self})
    }
}
#[cfg(test)]
#[test]
fn authority_gate_closes_after_key_revocation(){
    let authority=crate::durable_anchor::DurableAnchor::open(std::path::Path::new(":memory:")).unwrap();
    let b=Binding{tenant:"a".into(),incarnation:1,revision:2,artifact:[3;32],
        hardware_epoch:4,policy_digest:[5;32],signing_key:[6;32]};
    authority.enroll("a",crate::revision::Revision{number:2,digest:[5;32]}).unwrap();
    let gate=Gate::new(Lease::issue(b.clone(),10),&authority);
    let permit=gate.admit_current(&b,Some(1)).unwrap();
    authority.revoke_material(&b.signing_key).unwrap();
    assert!(gate.admit_current(&b,Some(1)).is_none());
    assert!(gate.admit_current(&b,Some(1)).is_none());
    drop(permit);
    gate.revoke_and_drain().unwrap();
}
