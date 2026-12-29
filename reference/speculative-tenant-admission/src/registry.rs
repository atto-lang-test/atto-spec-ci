//! In-memory host trust registry reference; persistence and rotation are external.
use crate::{auth::authenticate, policy::{validate, ValidatedPolicy}};
use ed25519_dalek::VerifyingKey;
use std::collections::{BTreeMap, BTreeSet};

pub struct Registry { keys: BTreeMap<String, Entry> }
struct Entry { key: VerifyingKey, issuer: String, tenant: String, revoked: bool }
impl Registry {
    pub fn new() -> Self { Self { keys: BTreeMap::new() } }
    pub(crate) fn register(&mut self, id: String, key: VerifyingKey,
        issuer: String, tenant: String) -> bool {
        if id.is_empty() || issuer.is_empty() || tenant.is_empty() ||
           key.is_weak() || self.keys.contains_key(&id) { return false; }
        self.keys.insert(id, Entry { key, issuer, tenant, revoked: false });
        true
    }
    pub(crate) fn revoke(&mut self, id: &str) -> bool {
        match self.keys.get_mut(id) {
            Some(entry) => { entry.revoked = true; true }
            None => false,
        }
    }
    pub(crate) fn verify(&self, id: &str, tenant: &str, audience: &str,
        payload: &[u8], signature: &[u8;64], now: Option<time::OffsetDateTime>,
        known: &BTreeSet<String>) -> Option<ValidatedPolicy> {
        let entry = self.keys.get(id)?;
        if entry.revoked || entry.tenant != tenant { return None; }
        let auth = authenticate(&entry.key, payload, signature)?;
        validate(auth, tenant, &entry.issuer, audience, now, known)
    }
}
