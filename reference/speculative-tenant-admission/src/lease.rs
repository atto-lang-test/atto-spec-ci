//! Host-only lease model; no scheduler integration or authenticated issuer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub tenant: String,
    pub incarnation: u64,
    pub revision: u64,
    pub policy_digest: [u8;32],
    pub signing_key: [u8;32],
    pub artifact: [u8; 32],
    pub hardware_epoch: u64,
}
pub struct Lease {
    binding: Binding,
    expires_at: u64,
    revoked: bool,
}
impl Lease {
    // Crate-internal: only a future trusted admission authority may issue.
    pub(crate) fn issue(binding: Binding, expires_at: u64) -> Self {
        Self { binding, expires_at, revoked: false }
    }
    pub fn revoke(&mut self) { self.revoked = true; }
    // Caller must hold the same dispatch/revocation synchronization boundary
    // through actual dispatch. A Boolean result is not a transferable permit.
    pub fn permits(&self, current: &Binding, trusted_now: Option<u64>) -> bool {
        !self.revoked && self.binding == *current &&
            trusted_now.is_some_and(|now| now < self.expires_at)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn binding() -> Binding {
        Binding { tenant: "a".into(), incarnation: 1, revision: 2,
                  artifact: [3;32], hardware_epoch: 4, policy_digest: [5;32], signing_key: [6;32] }
    }
    #[test] fn exact_binding_and_expiry() {
        let b = binding();
        let l = Lease::issue(b.clone(), 10);
        assert!(l.permits(&b, Some(9)));
        assert!(!l.permits(&b, Some(10)));
        assert!(!l.permits(&b, None));
    }
    #[test] fn all_binding_fields_are_fenced() {
        let b = binding();
        let l = Lease::issue(b.clone(), 10);
        let mut variants = vec![b.clone(); 7];
        variants[0].tenant = "b".into();
        variants[1].incarnation += 1;
        variants[2].revision += 1;
        variants[3].artifact[0] ^= 1;
        variants[4].hardware_epoch += 1;
        variants[5].policy_digest[0] ^= 1;
        variants[6].signing_key[0] ^= 1;
        for v in variants { assert!(!l.permits(&v, Some(1))); }
    }
    #[test] fn revocation_is_terminal() {
        let b = binding();
        let mut l = Lease::issue(b.clone(), 10);
        l.revoke();
        assert!(!l.permits(&b, Some(1)));
    }
}

/// Constructs a candidate lease only. Hardware qualification and synchronized
/// authority checks must precede use. All clock values are Unix seconds.
pub(crate) fn from_policy(policy: &crate::policy::ValidatedPolicy,
    incarnation:u64, artifact:[u8;32], hardware_epoch:u64,
    now:Option<time::OffsetDateTime>, requested_expiry:u64) -> Option<Lease> {
    let now=now?;
    let (start,end)=policy.validity();
    if now<start || now>=end || incarnation==0 || hardware_epoch==0 {return None;}
    let expires_at=requested_expiry.min(u64::try_from(end.unix_timestamp()).ok()?);
    if expires_at<=u64::try_from(now.unix_timestamp()).ok()? {return None;}
    let revision=policy.revision_binding();
    Some(Lease::issue(Binding {
        tenant:policy.tenant().to_owned(), incarnation, revision:revision.number,
        policy_digest:revision.digest, signing_key:policy.signing_key(),
        artifact, hardware_epoch,
    },expires_at))
}
