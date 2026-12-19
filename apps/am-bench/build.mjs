// Temporary source bridge. All inputs from AM-Bench are read-only. Keep the
// numerical worker, the presets and the HTML template from one reference build.
import {readFileSync,writeFileSync,renameSync} from 'node:fs'
import {basename,resolve} from 'node:path'
import {homedir} from 'node:os'
import {createRequire} from 'node:module'
import {gzipSync,gunzipSync} from 'node:zlib'
import {pathToFileURL} from 'node:url'
import {sceneSource} from './web/scene.mjs'
import {renderTemplate} from './web/template.mjs'

const root=resolve(process.env.AM_BENCH_SOURCE || resolve(homedir(),'Downloads/AM-Bench'))
const read=file=>readFileSync(resolve(root,file),'utf8')
const esbuild=createRequire(resolve(root,'space/package.json'))('esbuild')
const attrs=JSON.parse(readFileSync(0,'utf8'))
const wasm=readFileSync(resolve(process.env.CARGO_TARGET_DIR||'target','wasm32-unknown-unknown/release/am_bench.wasm'))
const adapter=file=>readFileSync(new URL('web/'+file,import.meta.url),'utf8')
const lcd=adapter('panel.cjs')
const transformer=adapter('transformer.mjs')
const abi=adapter('abi.cjs').replace('__CIRCUIT_WASM__',wasm.toString('base64'))

// Retain recorded RF windows and resources without having to recompute all
// sixteen presets on every change to the renderer. Rebundle both workers.
const base=read('outputs/Bench.html')
function embedded(start){
  const pos=base.indexOf(start)
  if(pos<0)throw Error('AM 参考工作台版本不匹配')
  const a=pos+start.length,b=base.indexOf("'",a)
  if(b<=a)throw Error('缺少预设数据')
  return base.slice(a,b)
}
const archive=embedded("unpackArchive('")
const program=gunzipSync(Buffer.from(embedded("browserSolver.init('"),'base64')).toString()
const boundary=program.indexOf(';\n')
if(!program.startsWith('globalThis.benchAssets=')||boundary<0)throw Error('缺少求解资源')
const assets=program.slice(0,boundary+2)
const {fingerprint}=await import(pathToFileURL(resolve(root,'src/native-version.mjs')))
if(JSON.parse(assets.slice(23,-2)).hash!==fingerprint())throw Error('参考求解器与源码版本不一致')

const layout=sceneSource(read,attrs,wasm)
const geometry=esbuild.buildSync({
  stdin:{contents:'import * as T from "three";\n'+layout.model+'\nmodule.exports=layoutOf',resolveDir:resolve(root,'space')},
  bundle:true,write:false,format:'cjs',minify:true,platform:'browser'
}).outputFiles[0].text

async function bundle(entry){
  let used=false,usedIF=false
  const result=await esbuild.build({
    absWorkingDir:root,bundle:true,write:false,platform:'browser',format:'iife',target:'es2022',
    minify:true,external:['fs'],...entry,
    plugins:[{name:'migration',setup(b){
      b.onResolve({filter:/^circuit:wasm$/},()=>({path:'abi',namespace:'rust'}))
      b.onLoad({filter:/.*/,namespace:'rust'},()=>({contents:abi,loader:'js'}))
      b.onLoad({filter:/\/src\/engine\/if-transformer\.mjs$/},()=>{
        usedIF=true
        return {contents:transformer,loader:'js',resolveDir:resolve(root,'src/engine')}
      })
      b.onResolve({filter:/^\.\/(binding|resources)\.mjs$/},args=>({path:resolve(root,'src/web',basename(args.path))}))
      b.onLoad({filter:/\/src\/lcd\.cjs$/},()=>{used=true;return {contents:lcd,loader:'js'}})
      b.onLoad({filter:/\/src\/geometry\.cjs$/},()=>({contents:geometry,loader:'js'}))
      b.onLoad({filter:/\/src\/engine\/breadboard\.mjs$/},args=>({
        contents:readFileSync(args.path,'utf8').replace('const pitch=2.54','const pitch='+attrs.board.pitch),
        loader:'js'
      }))
    }}]
  })
  if(entry.entryPoints&&!usedIF)throw Error('中周未接入 Rust')
  if(!used)throw Error('仪器没有绑定 Rust 屏幕')
  return result.outputFiles[0].text
}
const solver=await bundle({entryPoints:['src/web/worker.mjs']})
const instruments=await bundle({stdin:{resolveDir:resolve(root,'src'),contents:`
  const {InstrumentKernel}=require('./display.cjs')
  const {createInstrumentSession}=require('./instrument-session.cjs')
  const request=createInstrumentSession(InstrumentKernel)
  port.onmessage=({data:{id,method,params}})=>{
    try{port.postMessage({id,result:request(method,params)})}
    catch(error){port.postMessage({id,error:error.message})}
  }
`}})
const scene=esbuild.buildSync({stdin:{contents:layout.view,resolveDir:resolve(root,'space')},
  bundle:true,write:false,minify:true,legalComments:'none',target:'es2020'}).outputFiles[0].text
function script(src){return src.replaceAll('</script','<\\/script')}
const html=await renderTemplate({
  root,read,archive,
  worker:gzipSync(assets+solver).toString('base64'),
  instruments:script(instruments),
  three:'/*'+read('space/node_modules/three/LICENSE')+'*/\n'+script(scene),
  shell:readFileSync(new URL('web/shell.html',import.meta.url),'utf8')
})
writeFileSync('dist/am-bench.tmp',html)
renameSync('dist/am-bench.tmp','dist/am-bench.html')
