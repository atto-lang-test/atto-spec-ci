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
pub struct ValidatedPolicy { payload: Payload }
impl ValidatedPolicy {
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
        p.required_guarantees.iter().any(|g| !known.contains(g)) ||
        p.fallback.iter().any(|t| t <= &p.isolation) ||
        p.fallback.iter().collect::<BTreeSet<_>>().len() != p.fallback.len() {
        return None;
    }
    Some(ValidatedPolicy { payload: p })
}
