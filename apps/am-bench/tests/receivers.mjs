import puppeteer from 'puppeteer'
import assert from 'node:assert/strict'
import {pathToFileURL} from 'node:url'
import {readFileSync} from 'node:fs'

const refs=readFileSync(new URL('reference/after.jsonl',import.meta.url),'utf8').trim().split('\n').map(line=>JSON.parse(line))
const browser=await puppeteer.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  args:['--mute-audio','--disable-background-networking','--enable-unsafe-swiftshader']})
try{
  const page=await browser.newPage(),errors=[]
  page.on('pageerror',e=>{console.error(e);errors.push(e.message)})
  await page.setOfflineMode(true)
  await page.goto(pathToFileURL('dist/am-bench.html').href,{waitUntil:'domcontentloaded',timeout:60000})
  await page.waitForFunction(()=>!document.querySelector('main').inert&&get(i)?.space?.contacts)
  for(const idx of [1,2,5,4,3,0]){
    await page.evaluate(index=>{
      if($('extra').checked!==(index>=3))$('extra').click()
      $('types').children[index%3].click()
    },idx)
    await page.waitForFunction(index=>i===index&&get(i)?.wb?.[scene+'all']&&panel?.rgb&&transport?.n>0,{timeout:45000},idx)
    const snapshot=await page.evaluate(()=>[i,get(i).kernel.id,get(i).cv,get(i).space.contacts.find(c=>c.hole==='50b').closed])
    const expected=refs.find(q=>q.spec.i===idx&&q.spec.power.mode==='dp')
    console.log(snapshot)
    assert.deepEqual(snapshot,[idx,expected.id,expected.cv,true])
  }
  await page.click('#expandWorkbench')
  await page.click('#unplug')
  await page.waitForFunction(()=>!busy&&$('plugStatus').dataset.state==='open',{timeout:190000})
  const unplugged=await page.evaluate(()=>{
    const q=get(i),joint=q.space.contacts.find(c=>c.hole==='50b')
    return [joint.closed,q.network.parts.find(p=>p.ref===joint.ref).pins[1],q.wb[scene+'all'].samplesN]
  })
  console.log('50b',unplugged)
  assert.equal(unplugged[0],false)
  assert.match(unplugged[1],/^open\./)
  assert.equal(unplugged[2],50000)
  await page.click('#seatPlug')
  await page.waitForFunction(()=>!busy&&$('plugStatus').dataset.state==='closed',{timeout:60000})
  assert.equal(await page.evaluate(()=>get(i).kernel.id),refs[0].id)
  assert.deepEqual(errors,[])
  console.log('Receivers OK')
}finally{await browser.close();browser.process()?.stderr?.unref()}
