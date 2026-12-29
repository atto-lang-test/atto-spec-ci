import test from 'node:test';
import assert from 'node:assert/strict';

test('all majorities intersect for one to nine fixed voters', () => {
  for (let n = 1; n <= 9; n++) {
    const sets = [];
    for (let mask = 0; mask < 2 ** n; mask++) {
      const votes = mask.toString(2).replaceAll('0', '').length;
      if (votes > n - votes) sets.push(mask);
    }
    assert.ok(sets.includes(2 ** n - 1));
    for (const a of sets) for (const b of sets) assert.ok(a & b);
  }
});

test('explore preparation, abort, commit, lost replies and recovery', () => {
  const pending = [[0,'active','unknown']];
  const seen = new Set();
  while (pending.length) {
    const [votes, durable, observed] = pending.pop();
    const key = [votes,durable,observed].join('/');
    if (seen.has(key)) continue;
    seen.add(key);
    if (durable === 'commit') assert.equal(votes,7);
    if (observed !== 'unknown') assert.equal(observed,durable);
    if (durable === 'active') {
      for (const id of [1,2,4]) pending.push([votes | id,durable,observed]);
      pending.push([votes,'abort','unknown']);
      if (votes === 7) pending.push([votes,'commit','unknown']);
    } else {
      pending.push([votes,durable,durable], [votes,durable,'unknown']);
    }
  }
  assert.equal(seen.size,26);
});
