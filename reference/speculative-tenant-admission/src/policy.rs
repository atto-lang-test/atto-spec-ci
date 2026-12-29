use crate::auth::AuthenticatedPayload;
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Deserialize, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
enum Topology { SharedProcess, SeparateProcess, DedicatedVm, DedicatedHost }
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Ffi { Denied, QualifiedHostOnly }
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Timers { Restricted, Qualified }
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum CpuSharing { SameTrustDomain, ExclusiveCore, ExclusiveHost }

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    version: u32, tenant_id: String, trust_domain: String, revision: u64,
    issuer: String, audience: String, not_before: String, expires_at: String,
    isolation: Topology, required_guarantees: Vec<String>,
    native_ffi: Ffi, timers: Timers, cpu_sharing: CpuSharing,
    fallback: Vec<Topology>,
}
pub struct ValidatedPolicy { payload: Payload, digest: [u8;32], signing_key: [u8;32], start: time::OffsetDateTime, end: time::OffsetDateTime }
impl ValidatedPolicy {
    pub(crate) fn validity(&self) -> (time::OffsetDateTime,time::OffsetDateTime) { (self.start,self.end) }
    pub fn signing_key(&self) -> [u8;32] { self.signing_key }
    pub fn revision_binding(&self) -> crate::revision::Revision {
        crate::revision::Revision { number: self.payload.revision, digest: self.digest }
    }
    pub fn revision(&self) -> u64 { self.payload.revision }
    pub fn tenant(&self) -> &str { &self.payload.tenant_id }
}
/// Expected identities and time must originate from trusted host context.
/// Does not authorize execution or replace revision-anchor verification.
pub(crate) fn validate(auth: AuthenticatedPayload<'_>, tenant: &str,
    issuer: &str, audience: &str, now: Option<time::OffsetDateTime>,
    known: &BTreeSet<String>) -> Option<ValidatedPolicy> {
    let p: Payload = serde_json::from_slice(auth.bytes()).ok()?;
    let now = now?;
    let fmt = &time::format_description::well_known::Rfc3339;
    let start = time::OffsetDateTime::parse(&p.not_before, fmt).ok()?;
    let end = time::OffsetDateTime::parse(&p.expires_at, fmt).ok()?;
    if p.version != 1 || p.revision == 0 || p.revision > 9_007_199_254_740_991 ||
        p.tenant_id != tenant || p.issuer != issuer || p.audience != audience ||
        tenant.is_empty() || issuer.is_empty() || audience.is_empty() ||
        tenant.chars().count() > 128 || p.trust_domain.is_empty() ||
        p.trust_domain.chars().count() > 128 || start >= end || now < start || now >= end {
        return None;
    }
    let guarantees: BTreeSet<_> = p.required_guarantees.iter().collect();
    if guarantees.is_empty() || guarantees.len() != p.required_guarantees.len() ||
        p.required_guarantees.iter().any(|g| !known.contains(g) || !crate::valid_guarantee(g)) ||
        p.fallback.iter().any(|t| t <= &p.isolation) ||
        p.fallback.iter().collect::<BTreeSet<_>>().len() != p.fallback.len() {
        return None;
    }
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    hash.update(b"atto.tenant-policy.digest.v1\0");
    hash.update(auth.bytes());
    Some(ValidatedPolicy { payload: p, digest: hash.finalize().into(), signing_key: auth.signing_key(), start, end })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::authenticate;
    use ed25519_dalek::{Signer, SigningKey};
    const GOOD: &str = r#"{"version":1,"tenant_id":"a","trust_domain":"a","revision":2,"issuer":"authority","audience":"runtime","not_before":"2026-01-01T00:00:00Z","expires_at":"2027-01-01T00:00:00Z","isolation":"shared_process","required_guarantees":["bounds"],"native_ffi":"denied","timers":"restricted","cpu_sharing":"same_trust_domain","fallback":["separate_process"]}"#;
    fn check(payload: &str, now: Option<time::OffsetDateTime>) -> bool {
        let key = SigningKey::from_bytes(&[7;32]);
        let mut msg = b"atto.tenant-policy.v1\0".to_vec();
        msg.extend_from_slice(payload.as_bytes());
        let sig = key.sign(&msg).to_bytes();
        let auth = authenticate(&key.verifying_key(), payload.as_bytes(), &sig).unwrap();
        validate(auth,"a","authority","runtime",now,&BTreeSet::from(["bounds".to_string()])).is_some()
    }
    fn now() -> Option<time::OffsetDateTime> {
        Some(time::OffsetDateTime::from_unix_timestamp(1780000000).unwrap())
    }
    #[test] fn valid_signed_policy() { assert!(check(GOOD,now())); }
    #[test] fn rejects_identity_and_revision_errors() {
        for (a,b) in [(r#""tenant_id":"a""#,r#""tenant_id":"b""#),
                      (r#""issuer":"authority""#,r#""issuer":"other""#),
                      (r#""audience":"runtime""#,r#""audience":"other""#),
                      (r#""revision":2"#,r#""revision":0"#),
                      (r#""version":1"#,r#""version":2"#)] {
            assert!(!check(&GOOD.replace(a,b),now()));
        }
    }
    #[test] fn rejects_unknown_duplicate_and_downgrade() {
        for (a,b) in [(r#""version":1"#,r#""version":1,"extra":true"#),
                      (r#""version":1"#,r#""version":1,"version":1"#),
                      (r#"["bounds"]"#,r#"["unknown"]"#),
                      (r#"["bounds"]"#,r#"["bounds","bounds"]"#),
                      (r#"["separate_process"]"#,r#"["shared_process"]"#)] {
            assert!(!check(&GOOD.replace(a,b),now()));
        }
    }
    #[test] fn rejects_uncertain_or_outside_time() {
        assert!(!check(GOOD,None));
        assert!(!check(GOOD,Some(time::OffsetDateTime::UNIX_EPOCH)));
        assert!(!check(GOOD,Some(time::OffsetDateTime::from_unix_timestamp(1798761600).unwrap())));
    }
}
