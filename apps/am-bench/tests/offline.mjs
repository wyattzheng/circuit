// Verify both the native cold-start records and new WASM solves, using only the HTML file.
import puppeteer from 'puppeteer-core'
import assert from 'node:assert/strict'
import { mkdtempSync, copyFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
const dir = mkdtempSync(join(tmpdir(), 'circuit-offline-'))
let browser
try {
  const file = join(dir, '工作台.html')
  copyFileSync('dist/am-comparison.html', file)
  browser = await puppeteer.launch({
    headless: true,
    executablePath: process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    args: ['--mute-audio', '--disable-background-networking', '--enable-unsafe-swiftshader'],
  })
  const page = await browser.newPage(),
    errors = []
  const url = pathToFileURL(file).href
  page.on('pageerror', (e) => {
    console.error(e)
    errors.push(e.message)
  })
  page.on('request', (req) => {
    const s = req.url()
    if (s !== url && !/^(blob|data):/.test(s)) errors.push(s)
  })
  await page.setOfflineMode(true)
  await page.setViewport({ width: 1280, height: 800 })
  await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 60000 })
  const wait = (fn) => page.waitForFunction(fn, { timeout: 360000 })
  const read = () => page.evaluate(() => bench.snapshot)
  const shot = async (name) => {
    await new Promise((resolve) => setTimeout(resolve, 420))
    await page.screenshot({ path: 'dist/' + name + '.png' })
  }
  await wait(() => window.bench?.snapshot.reading)
  assert.equal(await page.$$eval('main,table,canvas', (els) => els.length), 1)
  assert.equal(await page.$$eval('#dock button', (b) => b.length), 4)
  for (const index of [0, 1, 2, 3, 4, 5, 0]) {
    await page.evaluate((i) => bench.switchTo(i), index)
    const s = await read()
    assert.equal(s.reading.samples, 50000)
    assert.equal(s.reading.rate, 200000000)
    assert.equal(s.config.index, index)
    assert.equal(s.hasAudio, true)
    assert.equal(s.reading.volts, 6)
    assert(s.reading.amps > 0)
    assert(Math.abs(s.reading.cv - [55.27, 55.36, 53.89, 51.17, 54.75, 53.89][index]) < 0.001)
  }
  await shot('desktop')
  await page.mouse.click(285, 207)
  await wait(() => !document.getElementById('cvTuner').hidden)
  const cv = () => page.$eval('#cvMark', (el) => parseFloat(el.value))
  const start = await cv()
  await page.click('#cvPlus')
  assert((await cv()) > start)
  await page.keyboard.press('Escape')
  await page.evaluate(() => bench.look(0, false))
  await page.mouse.click(1032, 236)
  await wait(() => bench.snapshot.view === 5)
  await page.evaluate(() => bench.look(5, false))
  await page.mouse.click(650, 352)
  await wait(() => !document.getElementById('quick').hidden)
  assert.equal(await page.$eval('#quickInput select', (el) => el.value), '3')
  await page.keyboard.press('Escape')
  for (const [index, name] of [
    [1, 'board'],
    [3, 'rod'],
    [7, 'power'],
    [5, 'scope'],
  ]) {
    await page.evaluate((v) => bench.look(v, false), index)
    await shot(name)
  }
  const frames = await page.evaluate(async () => {
    const image = () => document.querySelector('#stage').toDataURL()
    const first = image()
    await new Promise((resolve) => setTimeout(resolve, 270))
    return first !== image()
  })
  assert(frames, 'scope display is static')
  // Instrument keys change the display without rebuilding the receiver.
  const before = await read()
  await page.mouse.click(865, 669)
  const first = await read()
  assert.equal(first.scopeMode, 'am')
  assert.equal(first.spectrum.binHz, 4000)
  assert.equal(first.spectrum.samples, 50000)
  assert.equal(first.spectrum.flat, false)
  assert(first.spectrum.peakHz > 0 && first.spectrum.peakDbv < 0)
  assert.equal(first.revision, before.revision)
  await page.mouse.click(717, 669)
  assert.equal((await read()).scopeMode, 'rf')
  await page.keyboard.press('s')
  const centred = (await read()).spectrum
  assert.equal(centred.startHz, 419000)
  assert.equal(centred.endHz, 491000)
  await page.mouse.click(596, 325)
  const picked = (await read()).spectrum
  assert(picked.markerHz < centred.markerHz)
  assert.equal(picked.peakHz, centred.peakHz)
  await page.mouse.click(561, 669)
  assert.equal((await read()).spectrum, null)
  await page.keyboard.press('f')
  assert.equal((await read()).scopeMode, 'if')
  await page.evaluate(() => bench.switchTo(2))
  const changed = await read()
  assert.equal(changed.spectrum.samples, 50000)
  assert(changed.spectrum.peakHz > 420000 && changed.spectrum.peakHz < 490000)
  assert.notEqual(changed.spectrum.peakDbv, picked.peakDbv)
  await shot('fft-start')
  await page.mouse.click(417, 669)
  await page.select('#quickInput select[aria-label="示波器显示"]', 'af')
  await page.click('#install')
  assert.equal((await read()).spectrum.endHz, 20000)
  assert.equal((await read()).revision, changed.revision)
  await page.keyboard.press('s')
  assert.equal((await read()).spectrum.endHz, changed.reading.rate / 2)
  await page.keyboard.press('f')
  assert.equal((await read()).scopeMode, 'time')
  await page.evaluate(() => bench.switchTo(0))
  await page.evaluate(() => bench.look(0, false))
  for (const [width, height, name] of [
    [393, 852, 'portrait'],
    [320, 568, 'small'],
    [852, 393, 'landscape'],
    [768, 1024, 'tablet'],
    [1280, 800, 'workbench'],
  ]) {
    await page.setViewport({ width, height, hasTouch: true, isMobile: true })
    await shot(name)
    const rect = await page.$eval('#dock', (b) => b.getBoundingClientRect().toJSON())
    assert(rect.x >= 0 && rect.right <= width && rect.bottom <= height)
    assert(Math.abs(rect.x + rect.width / 2 - width / 2) < 1)
    await page.tap('#types button:nth-child(2)')
    await wait(() => bench.snapshot.config.index === 1)
    await page.tap('#types button:nth-child(3)')
    await wait(() => bench.snapshot.config.index === 2)
    await page.tap('#types button:first-child')
    await wait(() => bench.snapshot.config.index === 0)
  }
  await page.tap('#audioSwitch')
  await wait(() => bench.snapshot.playing)
  await page.tap('#audioSwitch')
  await wait(() => !bench.snapshot.playing)
  const good = async () => {
    await wait(
      () => bench.snapshot.reading?.seq >= 2 || document.querySelector('#alert').textContent.includes('失败'),
    )
    const state = await read()
    assert(state.reading, await page.$eval('#alert', (a) => a.textContent))
    return state
  }
  // Previewing a route must not replace the running solver or replay.
  const original = await read()
  await page.keyboard.press('j')
  const preview = () =>
    page.$eval('#jumper input', (el) => {
      el.value = '90'
      el.dispatchEvent(new Event('input'))
    })
  await preview()
  assert.equal((await read()).revision, original.revision)
  assert.equal((await read()).jumper.mm, original.jumper.home)
  await page.keyboard.press('Escape')
  await page.keyboard.press('j')
  await preview()
  await page.tap('#install')
  assert.equal((await read()).hasAudio, false)
  const tilted = await good()
  assert.equal(tilted.jumper.mm, 90)
  assert(tilted.reading.gain < original.reading.gain * 0.8)
  await page.tap('#types button:nth-child(2)')
  assert.equal((await read()).jumper.mm, 90)
  await page.keyboard.press('j')
  await page.tap('#jumper button')
  await page.tap('#install')
  const home = await read()
  assert.equal(home.jumper.mm, home.jumper.home)
  assert(home.hasAudio)
  await page.evaluate(() => bench.switchTo(0))
  console.log('Jumper preview, fresh solve, receiver switch and reset passed')
  await page.evaluate(() => bench.editPart('R1'))
  await page.$eval('#quickInput input', (x) => (x.value = '5100'))
  await page.tap('#install')
  const r = await good()
  assert.equal(r.config.changes.R1, 5100)
  assert(Math.abs(r.reading.vc1 - 4.35737953) < 1e-5)
  console.log('R1', r.reading)
  await page.evaluate(() => bench.look(5, false))
  await page.evaluate(() => bench.setScopeMode('rf'))
  await wait(() => bench.snapshot.reading?.seq >= 4)
  const live = await read()
  assert(live.spectrum.binHz <= 1000)
  assert.equal(live.spectrum.binHz, live.reading.rate / live.spectrum.samples)
  assert(Math.abs(live.spectrum.markerHz - 990000) <= live.spectrum.binHz / 2)
  await page.evaluate(() => {
    bench.look(0, false)
    bench.setScopeMode('time')
  })
  assert.equal((await read()).hasAudio, false)
  await page.tap('#audioSwitch')
  await wait(() => bench.snapshot.playing || document.querySelector('#alert').textContent.includes('失败'))
  assert((await read()).playing, await page.$eval('#alert', (el) => el.textContent))
  await page.tap('#audioSwitch')
  console.log('Live capture and new headphone audio passed')
  await page.evaluate(() => {
    bench.switchTo(0)
    bench.setOpen(true)
  })
  const unplugged = await good()
  assert(unplugged.config.open && unplugged.reading.gain < 100)
  await page.evaluate(() => bench.setOpen(false))
  assert((await read()).reading.gain > 44000)
  await page.evaluate(() => {
    bench.switchTo(5)
    bench.editPart('IFQ')
  })
  await page.select('#quickInput select', '1')
  await page.tap('#install')
  assert(Math.abs((await good()).reading.gain - 18359.52648) < 0.05)
  await page.evaluate(() => {
    bench.switchTo(0)
    bench.selectTap(2)
  })
  assert.equal((await good()).tap, 'Q2.C')
  await page.evaluate(() => {
    bench.switchTo(4)
    bench.setOpen(true)
  })
  await wait(
    () => document.querySelector('#alert').textContent.includes('不稳定极点') || bench.snapshot.reading,
  )
  assert.equal((await read()).reading, null)
  assert.equal((await read()).hasAudio, false)
  await page.evaluate(() => bench.setOpen(false))
  assert((await read()).reading)
  assert.deepEqual(errors, [])
  console.log('Passed offline UI, audio, scope, 6 circuits, 5 viewports and 5 fresh WASM solves')
} finally {
  await browser?.close()
  rmSync(dir, { recursive: true, force: true })
}
