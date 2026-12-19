// Standalone acceptance. Copy only the deliverable, disable the network and
// require a fresh circuit solve, live ADC windows, two surfaces and row charge.
import puppeteer from 'puppeteer'
import assert from 'node:assert/strict'
import {mkdtempSync,copyFileSync,rmSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {pathToFileURL} from 'node:url'

const dir=mkdtempSync(join(tmpdir(),'circuit-offline-'))
let b
try{
  const file=join(dir,'工作台.html')
  copyFileSync('dist/am-bench.html',file)
  b=await puppeteer.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
      args:['--mute-audio','--disable-background-networking','--enable-unsafe-swiftshader']})
  const page=await b.newPage(),errors=[]
  const url=pathToFileURL(file).href
  await page.setOfflineMode(true)
  await page.setViewport({width:1280,height:800})
  page.on('pageerror',e=>{console.error(e);errors.push(e.message)})
  page.on('request',r=>{if(r.url()!==url&&!/^(blob|data):/.test(r.url()))errors.push(r.url())})
  await page.goto(url,{waitUntil:'domcontentloaded',timeout:60000})
  const wait=fn=>page.waitForFunction(fn,{timeout:210000})
  await wait(()=>typeof panel==='object' && panel && powerFrame && transport?.n>=2)
  const inspect=()=>page.evaluate(()=>{
    const snapshot=(f,id)=>{
      const bytes=document.getElementById(id).getContext('2d').getImageData(0,0,f.w,f.h).data
      return {size:[f.w,f.h],pixels:f.rgb.length,match:bytes.every((x,j)=>x===f.rgb[j]),
        frames:f.frames,lit:f.light,charge:f.meanUA,volts:f.voltage.length}
    }
    return {i,id:get(i).kernel.id,cv:get(i).cv,scope:snapshot(panel,'scopePlot'),supply:snapshot(powerFrame,'powerPixels'),
      scans:transport.n,steps:heldRecord?.seq,pipeline:[...new Set(get(i).scope.pipeline.map(p=>p.op))],rod:get(i).space.rodUH,
      strips:get(i).space.electrostatic.strips,ready:!!(canSolve&&browserSolver.hash)}
  })
  const before=await inspect()
  console.log('Initial',before)
  assert.equal(before.ready,true)
  assert.deepEqual(before.scope.size,[320,240])
  assert.deepEqual(before.supply.size,[160,80])
  assert.equal(before.strips,126)
  assert.ok(before.rod>0)
  assert.ok(before.pipeline.includes('ADC') && before.pipeline.includes('TFTArray'))
  assert.ok(before.scope.match && before.supply.match)
  assert.ok(before.scope.charge>0 && before.supply.charge>0)
  const stage=await page.$('#stage')
  await page.screenshot({path:'dist/workbench.png'})
  for(const [i,key] of [[3,'rod'],[5,'scope'],[7,'power'],[0,null]]){
    await page.click('#views button:nth-child('+(i+1)+')')
    await page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))))
    if(key)await stage.screenshot({path:'dist/'+key+'.png'})
  }
  assert.equal((await inspect()).id,before.id)
  await page.click('#expandWorkbench')
  await page.evaluate(()=>{
    $('R1').value='5100'
    $('R1').dispatchEvent(new Event('change'))
    $('calculate').click()
  })
  await wait(()=>!busy&&values.R1===5100&&get(i)?.wb?.[scene+'all']&&heldRecord?.seq===0)
  const after=await inspect()
  assert.notEqual(before.id,after.id)
  console.log('R1 changed',after.id)
  await wait(()=>heldRecord?.seq>=1||transport?.error)
  const updated=await inspect()
  assert.ok(updated.steps>=1&&updated.scans>1&&updated.scope.match&&updated.supply.match)
  console.log('Live',updated)
  const check=await page.evaluate(()=>{
    $('roomStop').click()
    return {err:transport.error,samples:get(i).wb[scene+'all'].samplesN,live:transport.live}
  })
  assert.equal(check.samples,50000)
  assert.ok(!check.err&&check.live)
  assert.deepEqual(errors,[])
  console.log('Offline OK')
}finally{
  await b?.close()
  b?.process()?.stderr?.unref()
  rmSync(dir,{recursive:true,force:true})
}
