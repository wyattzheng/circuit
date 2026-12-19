import puppeteer from 'puppeteer'
import assert from 'node:assert/strict'
import {pathToFileURL} from 'node:url'

const browser=await puppeteer.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  args:['--mute-audio','--disable-background-networking','--enable-unsafe-swiftshader']})
try{
  const page=await browser.newPage(),errors=[]
  page.on('pageerror',e=>{console.error(e);errors.push(e.message)})
  page.on('console',e=>{if(e.type()==='error')errors.push(e.text().slice(0,300))})
  await page.setOfflineMode(true)
  const pause=ms=>new Promise(done=>setTimeout(done,ms))
  const viewport=(width,height)=>page.setViewport({width,height,isMobile:true,hasTouch:true,deviceScaleFactor:1})
  await viewport(390,844)
  await page.goto(pathToFileURL('dist/am-bench.html').href,{waitUntil:'domcontentloaded',timeout:60000})
  await page.waitForFunction(()=>typeof panel==='object'&&panel?.w&&powerFrame?.w&&transport?.n>0)
  const check=async (name,w,h)=>{
    await viewport(w,h)
    await pause(600)
    const scene=await page.evaluate(()=>{
      const dock=$('dock').getBoundingClientRect()
      return {bar:[dock.x,dock.y,dock.width,dock.height],width:innerWidth,height:innerHeight,
        actual:[$('stage').clientWidth,$('stage').clientHeight],
        buttons:[...document.querySelectorAll('button')].filter(b=>b.getClientRects().length).map(b=>b.textContent.trim()),
        text:document.body.innerText.trim().split(/\s+/)}
    })
    console.log(name,scene)
    assert.deepEqual(scene.actual,[w,h])
    assert.deepEqual(scene.buttons,['直放','再生','超外差',''])
    assert.deepEqual(scene.text,['直放','再生','超外差'])
    const [x,y,a,b]=scene.bar
    assert.ok(x>=0&&x+a<=w&&Math.abs(x+a/2-w/2)<1&&y+b<h)
    await page.screenshot({path:'dist/'+name+'.png'})
  }
  await check('portrait',390,844)
  for(const index of [1,2,0]){
    await page.tap('#types button:nth-child('+(index+1)+')')
    await page.waitForFunction(j=>i===j&&$('types').children[j].getAttribute('aria-pressed')==='true'&&transport?.n>0&&panel?.w===320,{timeout:9000},index)
  }
  await page.tap('#audioSwitch')
  await page.waitForFunction(()=>!!playing&&$('audioSwitch').getAttribute('aria-pressed')==='true',{timeout:3000})
  await page.tap('#audioSwitch')
  await page.waitForFunction(()=>!playing,{timeout:3000})
  await check('small',320,568)
  await check('landscape',844,390)
  await check('tablet',900,1100)
  await check('desktop',1280,800)
  await page.touchscreen.tap(260,210)
  await page.waitForSelector('#cvTuner:not([hidden])',{timeout:3000})
  await pause(550)
  await page.touchscreen.tap(64,65)
  await pause(550)
  assert.ok(await page.$eval('#cvTuner',e=>e.hidden))
  assert.deepEqual(errors,[])
  console.log('Touch and fullscreen OK')
}finally{await browser.close();browser.process()?.stderr?.unref()}
