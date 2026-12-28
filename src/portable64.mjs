// Reference arithmetic targets grant no authority and cannot attest guest support.
import {isDeepStrictEqual} from "node:util";
import {readProfileFile} from "./load-registry.mjs";
import {validateArchitectures} from "./architectures.mjs";

const expected = [
  ["amd64-linux",64,64,[1,15],"unqualified"],
  ["aarch64-freestanding-none",64,64,[4,4],"unqualified"],
  ["thumb-freestanding-eabi",32,32,[2,4],"require_fallback_or_reject","cortex_m4"],
  ["x86-freestanding-none",32,32,[1,15],"unqualified"],
  ["riscv32-freestanding-none",32,32,[2,4],"unqualified"],
  ["riscv64-freestanding-none",64,64,[2,4],"unqualified"],
  ["wasm32-freestanding",32,null,null,"no_shared_memory"]
].map(([id,pointer_bits,gpr_bits,instruction_bytes,atomic64,cpu]) =>
  ({id,pointer_bits,gpr_bits,instruction_bytes,atomic64,...(cpu ? {cpu} : {})}));

export function checkPortable64(doc) {
  const reference = {endian:"little",integer_bits:64,limb_bits:32,
    operations:["add","sub","mul","div","rem"],signedness:["unsigned","signed"]};
  if (!Array.isArray(doc?.targets) || doc.targets.length !== expected.length ||
      !isDeepStrictEqual(doc,{schema:"portable64-v1",guest:"NOT_EXECUTED",reference,targets:doc.targets}))
    throw Error("invalid portable64 reference contract");
  for (const row of expected)
    if (!isDeepStrictEqual(doc.targets.find(t=>t?.id===row.id),row))
      throw Error("invalid or missing portable64 target " + row.id);
  return doc;
}

export async function portable64() {
  return checkPortable64(await readProfileFile(new URL("../architectures/portable64-v1.json",import.meta.url)));
}

export async function inspectTargets(action,args){
  const ref=await portable64();
  const machines=await readProfileFile(new URL("../architectures/v1.json",import.meta.url));
  const validation=validateArchitectures(machines);
  if(!validation.ok) throw Error(validation.errors.join("\n"));
  const compilerTriples=machines.targets.map(t=>t.triple);
  const referenceOnly=ref.targets.map(t=>t.id);
  if(referenceOnly.some(id=>compilerTriples.includes(id))) throw Error("ambiguous target ID");
  if(action==="list" && !args.length) return {compilerTriples,referenceOnly};
  if(action==="check" && !args.length)
    return {structuralCheck:"OK",compilerTriples:compilerTriples.length,referenceOnly:referenceOnly.length};
  if(action==="describe" && args.length===1){
    const machine=machines.targets.find(t=>t.triple===args[0]);
    const row=ref.targets.find(t=>t.id===args[0]);
    if(machine) return {kind:"compiler",target:machine};
    if(row) return {kind:"referenceOnly",guest:ref.guest,target:row,reference:ref.reference};
    throw Error("unknown target "+args[0]);
  }
  throw Error("usage: targets list | targets describe <id> | targets check");
}
