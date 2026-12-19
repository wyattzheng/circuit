// Numerical migration oracle. Runtime HTML does not load the reference module.
import {readFileSync} from 'node:fs'
import {resolve} from 'node:path'
import {homedir} from 'node:os'
import {createRequire} from 'node:module'
import assert from 'node:assert/strict'
const root=process.env.AM_BENCH_SOURCE||resolve(homedir(),'Downloads/AM-Bench')
const old=createRequire(import.meta.url)(resolve(root,'src/lcd.cjs'))
const binary=readFileSync(resolve(process.env.CARGO_TARGET_DIR||'target','wasm32-unknown-unknown/release/am_bench.wasm'))
const source=readFileSync(new URL('../web/panel.cjs',import.meta.url),'utf8')
const migrated={}
const api=new WebAssembly.Instance(new WebAssembly.Module(binary)).exports
Function('module','require',source)(migrated,id=>{assert.equal(id,'circuit:wasm');return api})
const rust=migrated.exports

const errors={}
function compare(a,b){
  for(const name of ['ledA','ledV','light','meanUA','hold','frames','scanLine']){
    if(a[name]==null&&b[name]==null)continue
    assert.ok(Math.abs(a[name]-b[name])<1e-9,name)
  }
  for(const key of ['rgb','voltage','transmission','rowPC']){
    let d=0
    assert.equal(a[key].length,b[key].length)
    for(let i=0;i<a[key].length;i++) d=Math.max(d,Math.abs(a[key][i]-b[key][i]))
    errors[key]=Math.max(errors[key]||0,d)
    assert.ok(d<=(key==='rgb'?0:key==='rowPC'?1e-8:1e-6),key+' '+d)
  }
}
for(const [w,h] of [[320,240],[160,80],[7,5]]){
  const words=Uint16Array.from({length:w*h},(_,j)=>j*8171+271)
  const settings={hz:60,pf:.6,leak:1,ron:450,response:12,light:1,vdd:4.99325,frames:12}
  const pair=[old,rust].map(lib=>new lib.PanelCircuit(w,h))
  const frames=pair.map(model=>model.render(words,settings))
  compare(...frames)
  words.reverse()
  compare(...pair.map((model,i)=>model.render(words,{...settings,vdd:3.17},frames[i])))
  const clocks=[old,rust].map((lib,i)=>new lib.RowClock(frames[i]))
  for(const t of [0,1e-6,0.000227,0.00025,0.001,0.0159]){
    compare(...clocks.map(c=>c.advance(words,t,settings)))
    assert.equal(clocks[0].line,clocks[1].line)
    words.reverse()
  }
  compare(...pair.map(model=>model.render(words,{...settings,lampV:1,frames:1})))
  compare(...pair.map(model=>model.render(words,{...settings,light:0})))
  console.log(w,h,errors)
}
