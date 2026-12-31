import assert from 'node:assert/strict';
import {compileSource,evaluateReference} from '../src/compiler.mjs';
const {program,systemVerilog}=compileSource('pub fnc pick(u8 x): u8 { return (unless x neq 0 then x, 41; elif x neq 7 then x; x + 1 else 2, 88; fi) + 1; }');
for(let x=0;x<256;x++)
  if(x>=254)assert.throws(()=>evaluateReference(program,{x:BigInt(x)}),RangeError);
  else assert.equal(evaluateReference(program,{x:BigInt(x)}),BigInt(x===0?42:x===7?89:x+2));
const tree=program.expression.left;
assert.equal(tree.kind,'mux');
for(const node of [tree,tree.left,tree.right,tree.yes,tree.no,tree.no.no])assert(Object.isFrozen(node));
assert.match(systemVerilog,/\? /);
for(const expr of ['if x eq x then x else missing; 0 fi', 'if x eq x then 1, else x fi', 'if x eq x then x else x + y; 0 fi', 'if x eq x then x else 2; noisy(x); 0 fi', 'if x then x else 0 fi','if x eq 0 then x fi','if x eq 0 then 42 else noisy(x) fi',
    'if x eq x then x else y fi','if x eq y then x else x fi',
    'if x eq 0 then 1 '+'elif x eq 1 then 2 '.repeat(17)+'else 3 fi'])
  assert.throws(()=>compileSource('pub fnc bad(u8 x, u16 y): u8 { return '+expr+'; }'));
const input=compileSource('pub fnc pick(u8 x, u8 y): u8 { return if x eq 0 then x else y fi; }');
assert.throws(()=>evaluateReference(input.program,{x:0n,y:256n}),RangeError);
if(process.env.DUMP_RTL)process.stdout.write(systemVerilog);
