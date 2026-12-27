#![forbid(unsafe_code)]
// AI-assisted OpenAI ChatGPT. Experimental RUP-only kernel; not a verified theorem prover.
#[derive(Debug, PartialEq, Eq)]
pub enum Error { Limit, Literal, NotRup, MissingEmpty }
const MAX_VARS: usize = 4096;
const MAX_CLAUSES: usize = 4096;
const MAX_LITERALS: usize = 65536;
fn index(l: i32, n: usize) -> Result<usize, Error> {
    let i = l.unsigned_abs() as usize;
    if i == 0 || i > n { Err(Error::Literal) } else { Ok(i) }
}
/// Addition-only RUP. No parsing, RAT, deletions or semantic encoding.
/// Success establishes UNSAT of the supplied CNF only.
pub fn verify(n: usize, cnf: &[Vec<i32>], proof: &[Vec<i32>], mut fuel: usize) -> Result<(), Error> {
    if n > MAX_VARS || cnf.len().saturating_add(proof.len()) > MAX_CLAUSES { return Err(Error::Limit); }
    let mut total = 0usize;
    for c in cnf.iter().chain(proof) {
        total = total.saturating_add(c.len());
        if total > MAX_LITERALS { return Err(Error::Limit); }
        for &l in c { index(l,n)?; }
    }
    if proof.last().map_or(true, |c| !c.is_empty()) { return Err(Error::MissingEmpty); }
    let mut db: Vec<&[i32]> = cnf.iter().map(Vec::as_slice).collect();
    for c in proof {
        let mut a = vec![0i8; n+1];
        let mut conflict = false;
        for &l in c {
            let i = index(l,n)?;
            let v = if l > 0 { -1 } else { 1 };
            if a[i] == -v { conflict = true; break; }
            a[i] = v;
        }
        while !conflict {
            let mut changed = false;
            for d in &db {
                fuel = fuel.checked_sub(1).ok_or(Error::Limit)?;
                let mut unit = 0i32;
                let mut multiple = false;
                let mut satisfied = false;
                for &l in *d {
                    fuel = fuel.checked_sub(1).ok_or(Error::Limit)?;
                    let v = a[index(l,n)?];
                    if v == if l > 0 { 1 } else { -1 } { satisfied = true; break; }
                    if v == 0 {
                        if unit == 0 { unit = l; } else if unit != l { multiple = true; }
                    }
                }
                if satisfied { continue; }
                if unit == 0 { conflict = true; break; }
                if !multiple {
                    a[index(unit,n)?] = if unit > 0 { 1 } else { -1 };
                    changed = true;
                }
            }
            if !changed && !conflict { return Err(Error::NotRup); }
        }
        db.push(c);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn contradiction() { assert_eq!(verify(1,&[vec![1],vec![-1]],&[vec![]],100),Ok(())); }
    #[test] fn derived() { assert_eq!(verify(2,&[vec![1,2],vec![1,-2],vec![-1,2],vec![-1,-2]],&[vec![1],vec![]],1000),Ok(())); }
    #[test] fn satisfiable() { assert_eq!(verify(1,&[vec![1]],&[vec![]],100),Err(Error::NotRup)); }
    #[test] fn invalid_literal() { assert_eq!(verify(1,&[vec![i32::MIN]],&[vec![]],100),Err(Error::Literal)); }
    #[test] fn exhausted() { assert_eq!(verify(1,&[vec![1],vec![-1]],&[vec![]],0),Err(Error::Limit)); }
    #[test] fn missing_empty() { assert_eq!(verify(1,&[],&[vec![1]],100),Err(Error::MissingEmpty)); }
    #[test] fn forged_step() { assert_eq!(verify(2,&[vec![1]],&[vec![2],vec![]],100),Err(Error::NotRup)); }
    #[test] fn duplicate_literal() { assert_eq!(verify(1,&[vec![1,1],vec![-1]],&[vec![]],100),Ok(())); }
}
