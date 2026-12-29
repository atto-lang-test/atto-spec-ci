//! Host-only storage reference. Database rollback is not prevented by SQL.
use rusqlite::{params, Connection, TransactionBehavior, Result};

pub(crate) fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA recursive_triggers=ON;")?;
    db.execute_batch(include_str!("../trust.sql"))?;
    db.execute_batch(include_str!("../policy.sql"))
}

/// Caller must authenticate administrative authority and validate the new key.
/// Scope is inherited from the old key, not supplied by the caller.
pub(crate) fn rotate(db: &mut Connection, old: &str, new: &str,
    key: &ed25519_dalek::VerifyingKey, now: i64) -> Result<()> {
    if key.is_weak() { return Err(rusqlite::Error::InvalidQuery); }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let inserted = tx.execute(
        "INSERT INTO trusted_key(key_id,issuer,tenant_id,public_key)
         SELECT ?1,issuer,tenant_id,?2 FROM active_trusted_key
         WHERE key_id=?3 AND public_key != ?2",
        params![new, &key.as_bytes()[..], old])?;
    if inserted != 1 { return Err(rusqlite::Error::QueryReturnedNoRows); }
    tx.execute("INSERT INTO revoked_key(key_id,revoked_at) VALUES (?1,?2)", params![old,now])?;
    tx.commit()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;
    #[test] fn rotation_is_atomic_and_preserves_scope() {
        let mut db = Connection::open_in_memory().unwrap();
        initialize(&db).unwrap();
        let a = SigningKey::from_bytes(&[7;32]).verifying_key();
        let b = SigningKey::from_bytes(&[8;32]).verifying_key();
        db.execute("INSERT INTO trusted_key VALUES ('a','issuer','tenant',?1)",params![&a.as_bytes()[..]]).unwrap();
        assert!(rotate(&mut db,"a","b",&b,-1).is_err());
        let count: i64 = db.query_row("SELECT count(*) FROM trusted_key",[],|r|r.get(0)).unwrap();
        assert_eq!(count,1);
        rotate(&mut db,"a","b",&b,1).unwrap();
        let active: (String,String,String) = db.query_row(
            "SELECT key_id,issuer,tenant_id FROM active_trusted_key",[],
            |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap();
        assert_eq!(active,("b".into(),"issuer".into(),"tenant".into()));
        assert!(rotate(&mut db,"a","c",&a,2).is_err());
        assert!(db.execute("DELETE FROM revoked_key",[]).is_err());
        assert!(db.execute("UPDATE trusted_key SET tenant_id='other'",[]).is_err());
    }
}
