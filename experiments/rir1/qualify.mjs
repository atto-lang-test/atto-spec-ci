// Host-only differential qualification. Run with two local checkouts.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdtempSync,readFileSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';

const js=resolve(process.argv[2],'src/rir1.mjs');
const cpp=resolve(process.argv[3],'experiments/rir1.cpp');
const {lowerRir1}=await import(pathToFileURL(js));
const dir=mkdtempSync(join(tmpdir(),'rir1-'));
const flags=['-O2','-Wall','-Wextra','-Werror','-fsanitize=undefined','-fno-sanitize-recover=all'];
function run(cmd,args,input,status=0) {
  const r=spawnSync(cmd,args,{input,encoding:'utf8',maxBuffer:16000000});
  assert.equal(r.status,status,cmd+': '+(r.error??r.stderr));
  return r.stdout;
}
const check=join(dir,'check'), emit=join(dir,'emit'), exe=join(dir,'run');
const modulus=2n**64n;
function reference(rows,state) {
  const v=state.slice();
  for(const [op,d,s] of rows) {
    const a=v[d], b=v[s];
    if(op==='w') [v[d],v[s]]=[b,a];
    if(op==='a') v[d]=(a+b)%modulus;
    if(op==='s') v[d]=(a+modulus-b)%modulus;
    if(op==='x') v[d]=a^b;
  }
  return v;
}
const all=[];
for(const op of 'asxw') for(let i=0;i<4;i++) for(let j=0;j<4;j++)
  if(i!==j) all.push(op+i+j);
let seed=703n;
function next() { seed=(seed*6364136223846793005n+1n)%modulus; return seed; }
const sample=readFileSync('step.rir','utf8').trim().split('\n').slice(1);
const programs=[sample,['a01','s12'],all,Array.from({length:256},()=>all[Number(next()%48n)])];
const inputs=[];
for(const a of [0n,1n,modulus-1n,modulus/2n]) for(let i=0n;i<256n;i++)
  inputs.push([a,i,next(),next()]);
let rejected=0;
try {
  run('gcc',['-std=c11',...flags,'check.c','-o',check]);
  run('g++',['-std=c++17',...flags,cpp,'-o',emit]);
  for(const bad of ['','a11\n','s03','x04\n','w33\n','a01\n'.repeat(257),'\0'+'01\n']) {
    const src='RIR1\n'+bad;
    assert.throws(()=>lowerRir1(Buffer.from(src)));
    assert.equal(run(emit,[],src,1),'');
  }
  for(const [id,rows] of programs.entries()) {
    const src='RIR1\n'+rows.join('\n')+'\n';
    const {module,certificate}=lowerRir1(Buffer.from(src));
    const artifacts=[src,certificate,run(emit,[],src),module];
    const paths=['rir','inv','c','mjs'].map(ext=>join(dir,id+'.'+ext));
    artifacts.forEach((a,i)=>writeFileSync(paths[i],a));
    run(check,paths);
    if(id===0) {
      for(const [i,a] of artifacts.entries()) {
        const mutations=['',a.slice(0,-1),a+'\0',a+'\n'];
        for(let j=0;j<a.length;j++) mutations.push(a.slice(0,j)+'!'+a.slice(j+1));
        for(const m of mutations) {
          writeFileSync(paths[i],m);
          run(check,paths,undefined,1);
          rejected++;
        }
        writeFileSync(paths[i],a);
      }
      // Both directions are still exact inverses, but of the wrong program.
      const other=src.replace('a01','s01');
      const alt=lowerRir1(Buffer.from(other));
      [alt.certificate,run(emit,[],other),alt.module].forEach((a,i)=>writeFileSync(paths[i+1],a));
      run(check,paths,undefined,1);
      rejected++;
      artifacts.forEach((a,i)=>writeFileSync(paths[i],a));
    }
    run(check,paths);
    run('gcc',['-std=c11',...flags,'driver.c',paths[2],'-o',exe]);
    const {forward,inverse}=await import(pathToFileURL(paths[3]));
    const out=run(exe,[],inputs.map(v=>v.join(' ')+'\n').join('')).trim().split('\n');
    assert.equal(out.length,4*inputs.length);
    for(const [i,start] of inputs.entries()) {
      const v=new BigUint64Array(start);
      forward(v);
      assert.deepEqual([...v],reference(rows,start));
      assert.equal(v.join(' '),out[4*i]);
      inverse(v);
      assert.deepEqual([...v],start);
      assert.equal(v.join(' '),out[4*i+1]);
      inverse(v);
      assert.deepEqual(reference(rows,[...v]),start);
      assert.equal(v.join(' '),out[4*i+2]);
      forward(v);
      assert.deepEqual([...v],start);
      assert.equal(v.join(' '),out[4*i+3]);
    }
    const v=new BigUint64Array(inputs[0]);
    for(let i=0;i<10000;i++) forward(v);
    for(let i=0;i<10000;i++) inverse(v);
    assert.deepEqual([...v],inputs[0]);
    console.log(rows.length,'steps',inputs.length,'vectors',artifacts.map(a=>createHash('sha256').update(a).digest('hex')));
  }
  console.log(rejected,'negative validator cases');
} finally { rmSync(dir,{recursive:true,force:true}); }
