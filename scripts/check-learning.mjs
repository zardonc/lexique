import assert from 'node:assert/strict';
import { readFile, mkdir, writeFile } from 'node:fs/promises';
import { spawnSync } from 'node:child_process';
import { gzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';
import { cargoOutput } from './cargo-output.mjs';
import { invokeJson, JsonEntry } from './wasm-json.mjs';

const root=new URL('../',import.meta.url);
const fixtures=JSON.parse(await readFile(new URL('crates/core/tests/fixtures/learning.json',root),'utf8'));
fixtures.push(...JSON.parse(await readFile(new URL('crates/core/tests/fixtures/learning-host.json',root),'utf8')));
fixtures.push(...JSON.parse(await readFile(new URL('crates/core/tests/fixtures/web-sync.json',root),'utf8')));
const scheduling=JSON.parse(await readFile(new URL('crates/core/tests/fixtures/scheduling.json',root),'utf8'));
const all=[...fixtures,...scheduling.map(f=>({name:f.name,entry:JsonEntry.schedule,input:f.request,scheduling:f.expected,error:f.error}))];
const largeSnapshot=structuredClone(fixtures.find(f=>f.name==='snapshot_v6_web_completion').input);
for(let index=1;index<=100;index++) {
  largeSnapshot.snapshot.records.push({id:index,headword:`mot${index}`,reference:null,digest:[],import_source:{format:'csv',filename:'words.csv'},
    notes:'a'.repeat(12000),example_fr:'',example_zh:'',example_source:null,example_sense:null,more_examples:[],revision:1,
    created_at:1797681600000,updated_at:1797681600000,category_ids:[]});
  largeSnapshot.snapshot.sync_learning.identities.push({local_id:index,entity:{entity_kind:'vocabulary',sync_id:index.toString(16).padStart(32,'0'),generation:'1',parent_op_id:null}});
}
largeSnapshot.snapshot.identities.records=100;
all.push({name:'large_snapshot_preserves_learning_content',entry:JsonEntry.buildSnapshot,input:largeSnapshot,expected:{'/Ok/records/99/id':100,'/Ok/records/99/notes':'a'.repeat(12000),'/Ok/identities/records':100}});
const requests=all.map(f=>({entry:f.entry,input:typeof f.input==='string'?f.input:JSON.stringify(f.input)}));
const nativeOutput=cargoOutput(['--profile','dev'],{cwd:fileURLToPath(root)});
const nativePath=join(nativeOutput.directory,'examples',`learning${process.platform==='win32'?'.exe':''}`);
const native=spawnSync(nativePath,[],{input:requests.map(r=>JSON.stringify(r)).join('\n')+'\n',encoding:'utf8',timeout:60000,maxBuffer:128*1024*1024});
assert.ifError(native.error);
assert.equal(native.status,0,native.stderr);
const nativeResults=native.stdout.trim().split(/\r?\n/).map(JSON.parse);
assert.equal(nativeResults.length,all.length);
const wasmOutput=cargoOutput(['--target','wasm32-unknown-unknown','--profile','wasm'],{cwd:fileURLToPath(root)});
const wasmBytes=await readFile(join(wasmOutput.directory,'lexique_core.wasm'));
const module=await WebAssembly.compile(wasmBytes);
assert.deepEqual(WebAssembly.Module.imports(module),[],'The learning module must have no host imports');
const instance=await WebAssembly.instantiate(module,{});
const pointer=(value,path)=>path.split('/').slice(1).reduce((v,k)=>v?.[k.replaceAll('~1','/').replaceAll('~0','~')],value);
function subset(actual,expected,path) {
  if(expected!==null && typeof expected==='object') {
    for(const [key,value] of Object.entries(expected)) subset(actual?.[key],value,`${path}.${key}`);
  } else if(typeof expected==='number') assert.ok(Math.abs(actual-expected)<0.000001,`${path}: ${actual} != ${expected}`);
  else assert.equal(actual,expected,path);
}
for(const [index,fixture] of all.entries()) {
  const result=invokeJson(instance,fixture.entry,requests[index].input);
  assert.deepEqual(result,nativeResults[index],`${fixture.name}: native/WASM field mismatch`);
  assert.equal(instance.exports.abi_buffer_bytes(),0,'Temporary buffers must be released after reading');
  if(fixture.expected) for(const [path,expected] of Object.entries(fixture.expected)) assert.deepEqual(pointer(result,path),expected,`${fixture.name} ${path}`);
  else if(fixture.error) assert.ok(result.Err?.includes(fixture.error),`${fixture.name}: ${JSON.stringify(result)}`);
  else subset(result.Ok,fixture.scheduling,fixture.name);
}
const api=instance.exports;
const readResult=()=>JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(new Uint8Array(api.memory.buffer,api.abi_result()>>>0,api.abi_result_len()).slice()));
assert.equal(api.abi_request(1,16385),0);
api.abi_execute(1,0,16385);assert.match(readResult().Err,/limit/);api.abi_release();
const invalid=api.abi_request(1,1)>>>0;
new Uint8Array(api.memory.buffer,invalid,1).set([255]);api.abi_execute(1,invalid,1);assert.match(readResult().Err,/UTF-8/);api.abi_release();
api.abi_execute(1,invalid,1);assert.match(readResult().Err,/expired/);api.abi_release();
const valid=api.abi_request(1,2)>>>0;api.abi_execute(1,valid+1,2);assert.match(readResult().Err,/pointer/);api.abi_release();
const large=' '.repeat(8*1024*1024)+'{}';
const memory=[];
for(let iteration=0;iteration<4;iteration++) {
  const result=invokeJson(instance,JsonEntry.importSnapshot,large);
  assert.match(result.Err,/captured_at/);
  assert.equal(api.abi_buffer_bytes(),0);
  memory.push(api.memory.buffer.byteLength);
}
assert.equal(memory[3],memory[1],'Freed large allocations must be reused without repeated growth');
const largeOutputMemory=[];
let largeOutputBytes=0;
for(let iteration=0;iteration<4;iteration++) {
  const result=invokeJson(instance,JsonEntry.buildSnapshot,JSON.stringify(largeSnapshot));
  assert.equal(result.Ok.records.length,100);
  assert.equal(result.Ok.records[99].notes,'a'.repeat(12000));
  largeOutputBytes=Buffer.byteLength(JSON.stringify(result));
  assert.ok(largeOutputBytes>1024*1024,'Read a genuinely large valid snapshot result');
  assert.equal(api.abi_buffer_bytes(),0);
  largeOutputMemory.push(api.memory.buffer.byteLength);
}
assert.equal(largeOutputMemory[3],largeOutputMemory[1],'Valid large result allocations must be reused');
const report={platform:process.platform,arch:process.arch,node:process.version,learningFixtures:fixtures.length,schedulingFixtures:scheduling.length,parityCases:all.length,exactNativeWasmFields:true,
  imports:WebAssembly.Module.imports(module),temporaryBufferBytes:api.abi_buffer_bytes(),largeReadBytes:large.length,repeatedLargeMemoryBytes:memory,
  largeSnapshotRecords:100,largeOutputBytes,repeatedLargeOutputMemoryBytes:largeOutputMemory,
  wasmBytes:wasmBytes.length,gzipBytes:gzipSync(wasmBytes).length,designTargetBytes:350*1024};
const evidence=new URL('target/issue-278/',root);
await mkdir(evidence,{recursive:true});await writeFile(new URL('conformance.json',evidence),JSON.stringify(report,null,2)+'\n');
console.log(JSON.stringify(report,null,2));
