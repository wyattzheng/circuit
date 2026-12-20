// Recompute the calibration from the post-rewind sweeps only.
import { readFileSync } from 'node:fs'
import assert from 'node:assert/strict'
const read = name => JSON.parse(readFileSync(new URL(name, import.meta.url),'utf8'))
const b = read('bench.json')
const m = read('measurements.json')
const fit = read('q-fit.json')
const target = m.loss_calibration
const record = read(target.record)
const mean = a => a.reduce((x,y)=>x+y,0)/a.length
const near = (x,y,tol=1e-10) => assert.ok(Math.abs(x-y)<tol, x+' vs '+y)
const median2 = values => Number([...values].sort((a,b)=>a-b)[1].toPrecision(2))
assert.equal(m.setup.receiver_supply_V,0)
assert.equal(m.setup.C1_to_Q1,false)
assert.equal(m.setup.primary_turns,63)
assert.equal(b.secondary_turns,m.setup.secondary_turns)
assert.equal(b.secondary_turns,16)
assert.equal(b.gap_mm,m.setup.gap_mm)
assert.equal(b['DP.bridge'],m.measured.DP_switch_fit_Hz)
assert.equal(Math.round(b['DP.bridge']/1000),m.measured.DP_switch_kHz)
assert.equal(b.C1,m.nominal.C1_pF*1e-12)
for (const key of ['R1','R3','RX']) assert.equal(b[key],m.nominal.collector_ohm)
for (const key of ['R2','R4','RBX']) assert.equal(b[key],m.nominal.feedback_ohm)
assert.ok(!('sky.noise' in b))
assert.equal(target.record,m.coupling.record)
const samples = record.transfer.filter(r=>r.Hz>=100000 && r.Hz<=200000)
assert.deepEqual(samples.map(r=>r.Hz),[100000,150000,200000])
const k = mean(samples.map(({ss,sp,pp,ps})=>Math.sqrt(sp/ss*ps/pp)))
assert.equal(+k.toFixed(2),m.coupling.k)
assert.equal(b.coupling_k,m.coupling.k)

// Ignore series losses and the small probe capacitance in this low-frequency
// estimate. Correct for the tuned primary, including reflection at the secondary.
const estimate = m.inductance
const source = estimate.source_Vpp_assumed*1000/Math.sqrt(8)
const R = estimate.series_ohm + m.setup.generator_ohm_assumed
function microhenry({Hz,pp,ss},secondary){
  const v = secondary ? ss : pp
  const x = (Hz/(target.target_kHz*1000))**2
  const reactance = R*v/Math.sqrt(source**2-v**2)
  return 1e6*reactance/(2*Math.PI*Hz)*(1-x)/(secondary ? 1-(1-b.coupling_k**2)*x : 1)
}
for (const [secondary,L,H] of [[false,estimate.primary_uH,b.Lp],[true,estimate.secondary_uH,b.secondary_h]]) {
  const values = samples.map(row=>microhenry(row,secondary))
  near(median2(values),L)
  near(H*1e6,L)
}
near(b['C.primary']*1e12,estimate.primary_self_pF_assumed)
console.log('PASS 63:16, k',k.toFixed(4),'L (uH)',b.Lp*1e6,b.secondary_h*1e6)

function halfPower(points){
  const peak = points.reduce((a,b)=>a[1]>b[1]?a:b)
  const mid = points.indexOf(peak)
  const half = peak[1]/Math.sqrt(2)
  function cross(step){
    for(let i=mid+step; i>=0 && i<points.length; i+=step){
      const [f,v]=points[i]
      if(v>half)continue
      const [prev,y]=points[i-step]
      return prev+(f-prev)*Math.log(half/y)/Math.log(v/y)
    }
    assert.fail('Missing half-power crossing')
  }
  return peak[0]/(cross(1)-cross(-1))
}
const sweeps = record.entries.filter(e=>e.series_ohm===target.series_ohm).flatMap(e=>e.sweeps)
assert.deepEqual(sweeps.map(s=>s.tag),['load470k','load470kBack','return470k','return470kBack'])
assert.equal(target.series_ohm,470000)
near(mean(sweeps.map(s=>halfPower(s.points))),target.target_Q,.005)
near(mean(sweeps.map(s=>s.center_kHz)),target.target_kHz,.005)
near(target.target_kHz,fit.target_kHz)
near(target.target_Q,fit.target_Q)
near(b.CV*1e12,fit.cv_F*1e12)
near(b.ferrite_loss,fit.ferrite_loss)
near(b['C.primary']*1e12,fit.primary_F*1e12)
const final = fit.iterations.at(-1)
near(final.factor,b.ferrite_loss)
function validate(row){
  assert.equal(row.series_ohm,target.series_ohm)
  near(row.peak_kHz,target.target_kHz,.05)
  near(row.Q,target.target_Q,.03)
  near(row.cv_pF,b.CV*1e12)
  near(row.primary_pF,b['C.primary']*1e12)
  assert.equal(row.generator_ohm,m.setup.generator_ohm_assumed)
  assert.ok(Math.abs(row.supply_V)<.001)
}
validate(final.result)
const model = process.argv[2] ? JSON.parse(readFileSync(process.argv[2],'utf8')) : read('loads.json')
assert.deepEqual(model.map(r=>r.series_ohm),[510,5100,47000,470000])
validate(model.at(-1))
for(const {series_ohm,Q,peak_kHz,width_kHz} of model){
  near(peak_kHz/width_kHz,Q)
  const runs = record.entries.filter(e=>e.series_ohm===series_ohm)
  const observed = runs.map(e=>mean(e.sweeps.map(s=>halfPower(s.points))))
  assert.equal(runs.length,series_ohm>=47000?2:1)
  console.log(series_ohm,'ohm, measured Q',observed.map(q=>q.toFixed(2)).join(', '),'simulated Q',Q.toFixed(2))
}
console.log('PASS 470k fit, separate load checks')
