// Store the two equivalent parameters obtained with C1 removed and supply off.
import assert from 'node:assert/strict'
import {readFileSync,writeFileSync} from 'node:fs'
const url = name => new URL(name, import.meta.url)
const read = path => JSON.parse(readFileSync(path,'utf8'))
const report = read(process.argv[2])
const m = read(url('measurements.json'))
const {target_Q:target,target_kHz,series_ohm} = m.loss_calibration
assert.ok(Math.abs(report.target_Q-target)<1e-8)
const final = report.iterations.at(-1)
assert.ok(final.factor > 0 && final.factor === report.ferrite_loss)
assert.ok(Math.abs(final.result.Q-target)<0.03)
assert.ok(Math.abs(final.result.supply_V)<0.001)
assert.equal(report.target_kHz,target_kHz)
assert.ok(Math.abs(final.result.peak_kHz-target_kHz)<0.05)
assert.ok(report.primary_F > 0 && Math.abs(final.result.primary_pF - report.primary_F*1e12)<1e-9)
const bench = read(url('bench.json'))
assert.ok(Math.abs(bench['C.primary']/report.primary_F-1)<1e-10)
assert.ok(report.cv_F>0 && Math.abs(final.result.cv_pF-report.cv_F*1e12)<1e-9)
assert.equal(final.result.series_ohm,series_ohm)
assert.equal(final.result.generator_ohm,m.setup.generator_ohm_assumed)
bench.ferrite_loss = final.factor
bench.CV = report.cv_F
const save = (name,data) => writeFileSync(url(name),JSON.stringify(data,null,2)+'\n')
save('q-fit.json',report)
save('bench.json',bench)
console.log('Stored dial capacitance (pF)', final.result.cv_pF, 'loss scale', final.factor)
