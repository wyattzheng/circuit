// Force fresh circuit compilation. A preset-only check would miss the WASM adapter.
import puppeteer from 'puppeteer'
import assert from 'node:assert/strict'
import {pathToFileURL} from 'node:url'
const browser=await puppeteer.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  args:['--mute-audio','--disable-background-networking','--enable-unsafe-swiftshader']})
try{
  const page=await browser.newPage(),errors=[]
  page.on('pageerror',e=>{errors.push(e.message);console.error(e.message)})
  await page.setOfflineMode(true)
  await page.goto(pathToFileURL('dist/am-bench.html').href,{waitUntil:'domcontentloaded',timeout:60000})
  await page.waitForFunction(()=>typeof transport==='object'&&transport?.n>0)
  await page.evaluate(()=>{if(running)$('roomStop').click()})
  for(const i of [2,5])for(const coupled of [true,false]){
    const result=await page.evaluate(async (index,ifCoupled)=>{
      const original=presetBoard('dp',index,ifCoupled)
      const board=await browserSolver.request('run',{i:index,power:{mode:'dp'},config:{ifCoupled}})
      function stats(q){
        const c=q.ifChain
        return {id:q.kernel.id,cv:q.cv,coupled:c.coupled,turns:c.scenes[1].stages.map(s=>s.turns),
          v:c.scenes[1].detector,primary:c.scenes[1].stages.map(s=>s.primary)}
      }
      return {reference:stats(original),live:stats(board)}
    },i,coupled)
    const {reference,live}=result
    console.log(i,coupled,JSON.stringify(result))
    assert.equal(live.id,reference.id)
    assert.equal(live.cv,reference.cv)
    assert.equal(live.coupled,coupled)
    assert.deepEqual(live.turns,reference.turns)
    assert.ok(Math.abs(live.v/reference.v-1)<1e-6)
    for(const [j,v] of live.primary.entries())assert.ok(Math.abs(v/reference.primary[j]-1)<1e-6)
  }
  assert.deepEqual(errors,[])
}finally{await browser.close();browser.process()?.stderr?.unref()}
