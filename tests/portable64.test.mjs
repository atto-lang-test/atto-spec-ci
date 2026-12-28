import test from "node:test";
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {fileURLToPath} from "node:url";
import {checkPortable64,portable64} from "../src/portable64.mjs";
import {loadProfiles} from "../src/load-registry.mjs";
import {validateRegistry} from "../src/contract.mjs";

const cli=fileURLToPath(new URL("../bin/oreslang-target.mjs",import.meta.url));
const run=(...args)=>JSON.parse(execFileSync(process.execPath,[cli,"targets",...args],{stdio:"pipe"}));

test("reference and audit documents stay outside permission grants",async()=>{
  assert.equal(validateRegistry(await loadProfiles()).ok,true);
  assert.equal(run("check").referenceOnly,7);
  const {compilerTriples,referenceOnly}=run("list");
  assert.equal(run("describe",compilerTriples[0]).kind,"compiler");
  for(const id of referenceOnly){
    assert.ok(!compilerTriples.includes(id));
    const item=run("describe",id);
    assert.equal(item.kind,"referenceOnly");
    assert.equal(item.guest,"NOT_EXECUTED");
    assert.equal(item.target.id,id);
  }
  for(const args of [["describe","not-a-target"],["describe"],["list","extra"],["check","extra"]])
    assert.throws(()=>run(...args),e=>e.status===2);
});

test("reject incomplete, duplicate, forged and internally inconsistent targets",async()=>{
  const source=await portable64();
  for(const mutate of [
    d=>d.targets.pop(), d=>d.targets[0]=d.targets[1], d=>d.guest="PASSED",
    d=>d.targets[0].grants=["net.client"], d=>d.targets[2].atomic64="lock_free",
    d=>d.targets[0].pointer_bits=32, d=>d.targets[1].instruction_bytes=[1,15],
    d=>d.targets[6].gpr_bits=64, d=>d.reference.operations.pop()
  ]){
    const doc=structuredClone(source);
    mutate(doc);
    assert.throws(()=>checkPortable64(doc));
  }
});
