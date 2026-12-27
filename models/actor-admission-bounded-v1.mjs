// AI-assisted by OpenAI ChatGPT. Bounded abstract model, not guest execution.
import assert from 'node:assert/strict';
function admit(s,id) {
  if(s.live.includes(id) || s.live.length >= s.limit) return s;
  return {...s,live:[...s.live,id]};
}
function retire(s,id,epoch) {
  if(epoch !== s.epoch || !s.live.includes(id)) return s;
  return {...s,live:s.live.filter(x=>x!==id)};
}
function recover(s) {
  if(s.live.length) return s; // only quiescent checkpoint supported by this model
  return {...s,epoch:s.epoch+1};
}
for(const limit of [1,2,3]) {
  const initial={limit,epoch:0,live:[]};
  const queue=[initial], seen=new Set();
  while(queue.length) {
    const s=queue.pop(), key=JSON.stringify(s);
    if(seen.has(key)) continue;
    seen.add(key);
    assert(s.live.length<=limit);
    assert.equal(new Set(s.live).size,s.live.length);
    for(const id of [0,1,2]) {
      assert.equal(retire(s,id,s.epoch-1),s);
      queue.push(admit(s,id),retire(s,id,s.epoch));
    }
    if(s.epoch<2) queue.push(recover(s));
  }
  assert.equal(admit(admit(initial,0),1).live.length,Math.min(2,limit));
  console.log('bounded states',limit,seen.size);
}
// Suspension is a stutter step: the live reservation remains held.
const held=admit({limit:1,epoch:0,live:[]},0);
assert.equal(admit(held,1),held);
assert.equal(recover(held),held);
const next=admit(recover(retire(held,0,0)),0);
assert.equal(retire(next,0,0),next);
// Negative control: bypassing admission violates the serial invariant.
assert.throws(()=>assert([...held.live,1].length<=held.limit));
