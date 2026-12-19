import assert from 'node:assert/strict'
import {pathToFileURL} from 'node:url'
import puppeteer from 'puppeteer-core'

const browser=await puppeteer.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  args:['--mute-audio','--disable-background-networking','--enable-unsafe-swiftshader']})
try{
  const page=await browser.newPage(), errors=[]
  page.on('pageerror',e=>errors.push(e.message))
  await page.setOfflineMode(true)
  await page.setViewport({width:1280,height:800})
  await page.goto(pathToFileURL('dist/divider.html').href)
  const expect=async (rev,volts)=>{
    await page.waitForFunction(r=>Number(document.querySelector('#bench').dataset.revision)===r,{timeout:5000},rev)
    assert.equal(await page.$eval('#out',o=>o.value),volts)
  }
  await expect(1,'3.000')
  await page.mouse.move(130,200)
  await page.mouse.down()
  await page.mouse.move(290,260,{steps:5})
  await page.mouse.up()
  await page.click('#home')
  await expect(1,'3.000')
  await page.click('#blue')
  await expect(2,'0.000')
  await page.click('#toggle')
  await expect(3,'3.000')
  await page.click('#r1')
  await page.select('#value','2200')
  await expect(4,'1.875')
  await page.click('#reset')
  await expect(5,'3.000')
  await page.setViewport({width:390,height:844})
  await page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))))
  for(const key of ['#r1','#r2','#cap']){
    await page.click(key)
    await page.waitForSelector('aside:not([hidden])',{timeout:3000})
    await page.click('#dismiss')
  }
  assert.deepEqual(errors,[])
  console.log('Divider offline OK')
}finally{await browser.close();browser.process()?.stderr?.unref()}
