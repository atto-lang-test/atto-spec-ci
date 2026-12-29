//! External authority contract. Implementations must provide durable, linearizable
//! compare-and-swap, independently of the policy database and its backups.
use crate::{policy::ValidatedPolicy, revision::{compare, Revision, Verdict}};
#[derive(Debug, PartialEq, Eq)]
pub enum AnchorError { Unavailable, Conflict, Rejected }
pub trait Anchor {
    fn read(&self, tenant: &str) -> Result<Option<Revision>, AnchorError>;
    fn advance(&self, tenant: &str, expected: Revision, next: Revision)
        -> Result<(), AnchorError>;
}
/// Admission may only use a matching current revision. Publication is separate.
/// This snapshot check alone does not fence concurrent revocation or dispatch.
pub(crate) fn check_current(anchor: &impl Anchor, policy: &ValidatedPolicy)
    -> Result<(), AnchorError> {
    match compare(anchor.read(policy.tenant())?, policy.revision_binding()) {
        Verdict::Unchanged => Ok(()),
        _ => Err(AnchorError::Rejected),
    }
}
/// Only an authenticated administrative publisher may invoke this operation.
/// A crash after advance but before database publication must fail closed.
pub(crate) fn publish_revision(anchor: &impl Anchor, policy: &ValidatedPolicy)
    -> Result<(), AnchorError> {
    let old = anchor.read(policy.tenant())?.ok_or(AnchorError::Rejected)?;
    let next = policy.revision_binding();
    match compare(Some(old), next) {
        Verdict::Unchanged => Ok(()),
        Verdict::Advance => anchor.advance(policy.tenant(), old, next),
        Verdict::Reject => Err(AnchorError::Rejected),
    }
}
