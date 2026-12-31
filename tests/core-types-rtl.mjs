// Simulate RTL generated from core/types.atto against exact BigInt ranges.
// Usage: node tests/core-types-rtl.mjs GENERATED.sv (needs iverilog)
import {mkdtempSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {execFileSync} from 'node:child_process';
import assert from 'node:assert/strict';

assert(process.argv[2],'generated RTL path required');
const design=resolve(process.argv[2]);
const MIN=-(1n<<63n),MAX=(1n<<63n)-1n;
const constants={int_value_bits:64n,bool_value_bits:1n,byte_value_bits:8n,int_min_value:MIN,int_max_value:MAX};
const ranges={};
for(const bits of [8n,16n,32n,64n]){
  ranges['fits_i'+bits]=[-(1n<<(bits-1n)),(1n<<(bits-1n))-1n];
  ranges['fits_u'+bits]=[0n,(1n<<bits)-1n];
}
const hex=v=>"64'h"+BigInt.asUintN(64,v).toString(16);
const inputs=new Set([MIN,MIN+1n,MAX-1n,MAX,-1n,0n,1n]);
for(const [low,high] of Object.values(ranges))
  for(const v of [low-1n,low,low+1n,high-1n,high,high+1n])if(v>=MIN&&v<=MAX)inputs.add(v);
const wires=[],checks=[];
for(const [name,value] of Object.entries(constants)){
  wires.push(`wire [63:0] ${name}; ores_${name} u_${name}(.out_result(${name}));`);
  checks.push(`if(${name} !== ${hex(value)}) $fatal(1,"${name}");`);
}
for(const name of Object.keys(ranges))
  wires.push(`wire ${name}; ores_${name} u_${name}(.in_value(value),.out_result(${name}));`);
for(const v of inputs){
  checks.push(`value=${hex(v)}; #1;`);
  for(const [name,[low,high]] of Object.entries(ranges))
    checks.push(`if(${name} !== 1'b${v>=low&&v<=high?1:0}) $fatal(1,"${name}(${v})");`);
}
const dir=mkdtempSync(join(tmpdir(),'atto-core-types-'));
try{
  writeFileSync(join(dir,'tb.sv'),`module tb; reg [63:0] value=0;\n${wires.join('\n')}\ninitial begin #1;\n${checks.join('\n')}\n$display("SIM_DONE"); $finish; end endmodule\n`);
  execFileSync('iverilog',['-g2012','-s','tb','-o',join(dir,'sim'),design,join(dir,'tb.sv')],{stdio:'inherit'});
  assert.match(execFileSync('vvp',[join(dir,'sim')],{encoding:'utf8',timeout:30000}),/^SIM_DONE$/m);
  console.log(`CORE_TYPES_RTL_SIM_PASS: ${inputs.size} inputs through ${Object.keys(ranges).length} predicates; ${Object.keys(constants).length} constants`);
}finally{rmSync(dir,{recursive:true,force:true});}
