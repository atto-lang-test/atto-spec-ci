import test from 'node:test';
import assert from 'node:assert/strict';
import {compileSource,parseHardwareSource,evaluateReference,HardwareSourceError}
  from '../src/compiler.mjs';

const run=(source,inputs)=>{
  try{return evaluateReference(parseHardwareSource(source),inputs);}
  catch(e){if(/checked unsigned/.test(e.message))return 'fault';throw e;}
};
const rejects=(source,code)=>assert.throws(()=>compileSource(source),
  e=>e instanceof HardwareSourceError&&e.code===code,source);

test('checked and wrapping operations agree exactly when nothing overflows',()=>{
  for(const [op,name,exact] of [['+','wrapping_add',(a,b)=>a+b],['-','wrapping_sub',(a,b)=>a-b]]){
    const checked='fnc f(u4 a,u4 b): u4 { return a '+op+' b; }';
    const wrapping='fnc f(u4 a,u4 b): u4 { return '+name+'(a, b); }';
    for(let a=0;a<16;a++)for(let b=0;b<16;b++){
      const inputs={a:BigInt(a),b:BigInt(b)},v=exact(a,b);
      assert.equal(run(wrapping,inputs),BigInt(v&15));
      assert.equal(run(checked,inputs),v<0||v>15?'fault':BigInt(v));
    }
  }
});
test('boundaries at one bit and 64 bits',()=>{
  const max=(1n<<64n)-1n;
  assert.equal(run('fnc f(u64 a): u64 { return a + 1; }',{a:max}),'fault');
  assert.equal(run('fnc f(u64 a): u64 { return a + 1; }',{a:max-1n}),max);
  assert.equal(run('fnc f(u64 a): u64 { return wrapping_add(a, 1); }',{a:max}),0n);
  assert.equal(run('fnc f(u1 a): u1 { return a + 1; }',{a:1n}),'fault');
  assert.equal(run('fnc f(u1 a): u1 { return a - 1; }',{a:0n}),'fault');
});
test('an intermediate overflow faults even if the exact total fits',()=>{
  const source='fnc f(u8 a,u8 b): u8 { return a - b + b; }';
  assert.equal(run(source,{a:1n,b:2n}),'fault');
  assert.equal(run(source,{a:2n,b:1n}),2n);
});
test('only the selected conditional arm can fault',()=>{
  const source='fnc dec(u8 a): u8 { return if a eq 0 then 0 else a - 1 fi; }';
  assert.equal(run(source,{a:0n}),0n);
  assert.equal(run(source,{a:9n}),8n);
  assert.match(compileSource(source).systemVerilog,/assign out_fault = \(\(in_a == 8'd0\) \? 1'b0 : t_0\[8\]\);/);
  const condition='fnc f(u8 a): u8 { return if a + 1 eq 1 then 7 else 9 fi; }';
  assert.equal(run(condition,{a:255n}),'fault');
});
test('modules without checked operations keep their ports',()=>{
  for(const e of ['wrapping_add(a, b)','wrapping_sub(a, b)','a & b','a'])
    assert.doesNotMatch(compileSource('fnc f(u8 a,u8 b): u8 { return '+e+'; }').systemVerilog,/out_fault/);
  assert.match(compileSource('fnc f(u8 a,u8 b): u8 { return a + b; }').systemVerilog,/output logic out_fault/);
});
test('discarded checked arithmetic is rejected, discarded total work is not',()=>{
  const arm=e=>'fnc f(u8 a): u8 { return if a eq 0 then '+e+' else a fi; }';
  rejects(arm('a + 1, a'),'HDL_DISCARDED_FAULT');
  rejects(arm('if a eq 1 then a - 1 else a fi; a'),'HDL_DISCARDED_FAULT');
  assert.equal(run(arm('wrapping_add(a, 1), 5'),{a:0n}),5n);
});
test('wrapping intrinsics are contextual, exact in shape and cannot be shadowed',()=>{
  assert.equal(run('fnc f(u8 wrapping_add): u8 { return wrapping_add; }',{wrapping_add:3n}),3n);
  rejects('fnc f(u8 wrapping_add): u8 { return wrapping_add(wrapping_add, 1); }','HDL_INTRINSIC_SHADOW');
  rejects('fnc wrapping_sub(u8 a): u8 { return wrapping_sub(a, 1); }','HDL_INTRINSIC_SHADOW');
  rejects('fnc f(u8 a,u16 b): u8 { return wrapping_add(a, b); }','HDL_MISMATCH');
  rejects('fnc f(u8 a): u8 { return wrapping_add(a); }','HDL_SYNTAX');
  rejects('fnc f(u8 a): u8 { return wrapping_mul(a, a); }','HDL_UNBOUND');
});
