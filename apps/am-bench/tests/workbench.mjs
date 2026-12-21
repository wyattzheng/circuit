// Exercise actual, consecutive Wasm solves with the network disabled.
import assert from 'node:assert/strict'
import { pathToFileURL } from 'node:url'
import puppeteer from 'puppeteer-core'

const browser = await puppeteer.launch({
  executablePath: process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  headless: true,
  args: ['--enable-unsafe-swiftshader', '--disable-background-networking', '--mute-audio'],
})
try {
  const page = await browser.newPage()
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  await page.setViewport({ width: 1240, height: 810 })
  await page.setOfflineMode(true)
  await page.goto(pathToFileURL('dist/am-bench.html').href, { waitUntil: 'domcontentloaded' })
  const check = async (index, tap, seq = 2, mode = 'am') => {
    await page.waitForFunction(
      (n) => window.bench?.snapshot.reading?.seq >= n || /失败|无法/.test(document.getElementById('alert').textContent),
      { timeout: 180000 }, seq,
    )
    const s = await page.evaluate(() => window.bench.snapshot)
    const error = await page.$eval('#alert', (el) => el.hidden ? '' : el.textContent)
    assert.ok(s.reading && !error, error)
    assert.equal(s.config.index, index)
    assert.equal(s.config.tap, tap)
    assert.equal(s.config.extension, false)
    assert.equal(s.config.collectorLead, false)
    assert.equal(s.reading.samples, 50000)
    assert.equal(s.config.cells, index === 0)
    assert.equal(s.wiring.cells, s.config.cells)
    if (s.config.cells) assert.ok(s.reading.volts > 5.9 && s.reading.volts < 6)
    else assert.equal(s.reading.volts, 6)
    assert.ok(s.reading.amps > 0)
    assert.ok(s.reading.seq >= seq)
    assert.equal(s.scopeMode, mode)
    assert.equal(s.spectrum.flat, false)
    assert.deepEqual(errors, [])
    console.log(s.tap, s.reading.cv, s.reading.seq, s.spectrum.peakHz)
    return s
  }
  const first = await check(0, 2)
  assert.equal(first.config.leadSpacing, 50)
  assert.ok(Math.abs(first.reading.cv - 124) < 0.001)
  assert.equal(first.wiring.connected, true)
  assert.equal(await page.$eval('#pair', el => el.offsetWidth), 0)
  assert.ok(first.spectrum.peakHz > 650e3 && first.spectrum.peakHz < 720e3)
  await page.screenshot({ path: 'dist/S9018-workbench.png' })
  await page.evaluate(() => window.bench.next())
  await check(0, 2, 3)
  // Exercise both controls in the offline app, using the actual ADC spectrum.
  await page.click('#gap')
  await page.select('[aria-label="级间串阻"]', 'yes')
  await page.click('#install')
  await page.evaluate(() => window.bench.setScopeMode('return'))
  const direct = await check(0, 2, 2, 'return')
  assert.equal(direct.config.changes.series_bypass, 1)
  assert.ok(direct.spectrum.peakHz > 16e6 && direct.spectrum.peakHz < 18e6)
  await page.click('#inputNode')
  await page.select('[aria-label="地夹接法"]', 'yes')
  await page.click('#install')
  const long = await check(0, 2, 2, 'return')
  assert.equal(long.config.changes.ground_mm, 500)
  assert.ok(long.spectrum.peakHz > 15e6 && long.spectrum.peakHz < 16e6)
  assert.ok(long.spectrum.peakDbv > direct.spectrum.peakDbv)
  // Restore the stable hookup before moving the tip to the detector.
  await page.click('#gap')
  await page.select('[aria-label="级间串阻"]', 'no')
  await page.click('#install')
  await page.click('#inputNode')
  await page.select('[aria-label="地夹接法"]', 'no')
  await page.select('[aria-label="探头位置 · 10×"]', '4')
  await page.select('[aria-label="示波器显示"]', 'am')
  await page.click('#install')
  await check(0, 4)
  await page.click('#layout')
  await check(3, 2)
} finally {
  await browser.close()
}
