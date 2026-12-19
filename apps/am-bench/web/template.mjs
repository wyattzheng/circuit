// Source-level adapter to the existing controls. Only data and code explicitly
// provided by the application enter the view. Never patch a compiled HTML page.
import {resolve} from 'node:path'
import {readdirSync} from 'node:fs'
import {pathToFileURL} from 'node:url'

export async function renderTemplate({root,read,worker,archive,instruments,three,shell}){
  const load=file=>import(pathToFileURL(resolve(root,'src',file)).href)
  const {connectionList}=await load('engine/connection-list.mjs')
  const {TuningDial}=await load('engine/tuning.mjs')
  const defaults=JSON.parse(read('src/engine/defaults.json'))
  const {materials,propagation,...base}=defaults.config
  const {tuningFor}=await load('tuned.mjs')
  const ranges=JSON.parse(read('src/engine/ranges.json'))
  const vars={
    WORKER:worker, POWERDATA:archive, THREE:three,
    INSTRUMENT:'const instruments=new InstrumentClient(function(port=self){\n'+instruments+'\n});',
    POWERDEFAULTS:JSON.stringify(defaults.power),
    MATDEFAULTS:JSON.stringify(materials),
    MATLIMITS:JSON.stringify(Object.entries(ranges.materials).map(([k,v])=>[k,...v])),
    GROUNDDEFAULT:JSON.stringify({km:base.farKM,plan:propagation,carrier:990000}),
    BASE:JSON.stringify(base),
    TUNINGS:JSON.stringify(Array.from({length:6},(_,i)=>tuningFor(i))),
    NOTICES:readdirSync(resolve(root,'native/licenses')).filter(f=>f.endsWith('.txt')).sort()
      .map(f=>f+'\n'+read('native/licenses/'+f)).join('\n\n')
  }
  const files={GROUND_HTML:'ground.html',GROUND_JS:'ground.js',MEASURE:'measurements.html',
    CLIENT:'kernel-client.js',SCENE:'scene.html',MATPANEL:'materials.html',CSS:'scene.css',
    WIRING:'wiring.js',ROOMUI:'ui.js',EDGEUI:'edges.js',MATUI:'materials.js'}
  for(const [k,file] of Object.entries(files))vars[k]=read('space/'+file)
  vars.CLIENT=connectionList.toString()+'\n'+TuningDial.toString()+'\n'+vars.CLIENT
  vars.GROUND_JS=vars.GROUND_JS.replace('__GROUNDDEFAULT__',()=>vars.GROUNDDEFAULT)
  vars.SCENE=vars.SCENE.replace('__MATPANEL__',()=>vars.MATPANEL)
  return read('src/index.html').replace('width=device-width,initial-scale=1','width=device-width,initial-scale=1,viewport-fit=cover').replace('</main>',()=>'</main>'+shell)
    .replace(/__([A-Z_]+)__/g,(_,key)=>{
      if(!Object.hasOwn(vars,key))throw Error('未提供模板参数 '+key)
      return vars[key]
    })
}
