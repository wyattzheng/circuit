import {
  decode,
  moduleWasm,
  lens,
  present,
  refresh,
  inspect,
  previewJumper,
  selectDisplay,
  spectrum,
} from './runtime.js'
import { view, look, enableInput } from './navigation.js'
import { $, showScope, showSupply, resetDisplays, mount, positionDial, positionJumper } from './scene.js'
function spanLabel(low, high) {
  if (low >= 1e6) return 'FFT · ' + low / 1e6 + '–' + high / 1e6 + ' MHz'
  if (low) return 'FFT · ' + (high + low) / 2000 + ' ± ' + (high - low) / 2000 + ' kHz'
  return 'FFT · 0–' + (high >= 1e6 ? high / 1e6 + ' MHz' : high / 1e3 + ' kHz')
}
const wired = assets.wired
let scopeMode = wired ? 'am' : 'time',
  cursor = null,
  lastSpan = 'am'
function setScopeMode(mode, x = null) {
  selectDisplay({ mode, cursor: x })
  cursor = x
  scopeMode = mode
  if (mode !== 'time') lastSpan = mode
  if (reading) showScope(refresh())
}
function scopeKey(key, x) {
  hideTools()
  if (key === 'screen') {
    if (view !== 5) look(5)
    else if (scopeMode === 'time') editPart('scope')
    else setScopeMode(scopeMode, x)
    return
  }
  if (view !== 5) look(5)
  if (key === 'span') {
    const modes = attributes.spans.map(([name]) => name)
    setScopeMode(modes[(modes.indexOf(scopeMode) + 1) % modes.length])
  } else if (key === 'fft') {
    setScopeMode(scopeMode === 'time' ? lastSpan : 'time')
  } else if (key === 'time') setScopeMode('time')
  else editPart('scope')
}
const stage = $('stage')
const workerURL = URL.createObjectURL(new Blob([assets.worker], { type: 'text/javascript' }))
const defaults = (index) => ({
  index,
  cells: false,
  open: false,
  tank: false,
  flip: false,
  jumperMm: null,
  tap: 3,
  changes: {},
})
let config = wired ? { ...defaults(assets.fixture.layouts[0][0]), tap: assets.fixture.tap, ...assets.fixture.wiring } : defaults(0),
  lead,
  attributes,
  revision = 0,
  worker,
  busy = false,
  reading = null,
  playing = false,
  context,
  player,
  pcm,
  pendingSound = false
const soundButton = document.getElementById('audioSwitch')
const status = document.getElementById('alert')
let notice
function notify(message, persist = false) {
  clearTimeout(notice)
  status.textContent = message
  status.hidden = !message
  if (!persist)
    notice = setTimeout(() => {
      status.hidden = true
    }, 3700)
}
function stopAudio() {
  pendingSound = false
  if (player) {
    player.stop()
    player.disconnect()
    player = null
  }
  playing = false
  soundButton.setAttribute('aria-pressed', 'false')
  soundButton.setAttribute('aria-label', '试听')
}
function play() {
  if (!pcm || !context) return
  const buffer = context.createBuffer(1, pcm.length, 16000)
  const channel = buffer.getChannelData(0)
  let peak = 0
  for (const v of pcm) peak = Math.max(peak, Math.abs(v))
  // A listening gain only. Keep the pressure samples intact in Pa.
  const level = 0.38 / Math.max(1e-12, peak)
  for (let i = 0; i < pcm.length; i++) channel[i] = level * pcm[i] * Math.min(1, i / 120, (pcm.length - i - 1) / 120)
  player = context.createBufferSource()
  player.buffer = buffer
  player.loop = true
  player.connect(context.destination)
  player.start()
  playing = true
  soundButton.setAttribute('aria-pressed', 'true')
  soundButton.setAttribute('aria-label', '暂停试听')
}
soundButton.onclick = async () => {
  if (playing || pendingSound) {
    stopAudio()
    notify('')
    return
  }
  const start = revision
  try {
    context ??= new AudioContext()
    await context.resume()
  } catch {
    notify('浏览器无法启动音频，请检查声音权限')
    return
  }
  if (revision !== start || playing || pendingSound) return
  if (pcm) {
    play()
    return
  }
  pendingSound = true
  notify('正在计算耳机声压…', true)
  if (!busy) solve('sound')
}
function showPacket(bytes) {
  const frame = present(bytes)
  showScope(frame.scope)
  if (!config.cells) showSupply(frame.supply)
  reading = { ...frame.reading, revision }
  const { cv } = reading
  soundButton.disabled = !!wired
  if ($('cvTuner').hidden) setDial(cv)
}
let lastFrame = 0,
  focusSince = 0,
  halted = false
function animate(now) {
  requestAnimationFrame(animate)
  if (!reading || now - lastFrame < 54) return
  lastFrame = now
  showScope(refresh())
  // When inspecting the instrument, compute successive physical acquisitions.
  // Do not queue work for background tabs or a failed circuit.
  if (view !== 5) {
    focusSince = 0
    return
  }
  if (!focusSince) focusSince = now
  if (now - focusSince > 1700 && !busy && !halted && !document.hidden) solve()
}
function solve(method = 'capture') {
  if (busy) return
  busy = true
  const start = !worker
  if (start) {
    worker = new Worker(workerURL)
    const version = revision
    worker.onerror = (e) => {
      if (version === revision) {
        busy = false
        halted = true
        pendingSound = false
        notify(e.message, true)
      }
    }
    worker.onmessage = ({ data }) => {
      if (version !== revision) return
      if (data.method === 'geometry') {
        lead = data.lead
        markWires()
        return
      }
      busy = false
      if (data.error) {
        halted = true
        pendingSound = false
        notify('求解失败 · ' + data.error, true)
        return
      }
      if (data.method === 'sound') {
        pcm = new Float32Array(data.bytes.buffer)
        if (pendingSound) {
          pendingSound = false
          notify('')
          play()
        }
        return
      }
      showPacket(data.bytes)
      if (pendingSound) {
        solve('sound')
        return
      }
      notify('')
      if (reading.seq < 2) solve()
    }
  }
  worker.postMessage({
    method,
    display: { mode: scopeMode, cursor },
    ...(start ? { module: moduleWasm, configuration: config } : {}),
  })
}
function change(next) {
  let data
  try {
    data = inspect(next)
  } catch (error) {
    notify('无法应用接线 · ' + error.message)
    return
  }
  // The circuit definition owns the installed power source.
  if (wired) next.cells = data.geometry.bench.cells
  const refit = next.index !== config.index || next.changes.ground_mm !== config.changes.ground_mm
  const resume = playing
  stopAudio()
  worker?.terminate()
  worker = null
  busy = false
  halted = false
  focusSince = 0
  const i = next.index
  const pristine =
    !next.cells &&
    !next.tank &&
    !next.open &&
    !next.flip &&
    next.jumperMm == null &&
    next.tap === 3 &&
    !Object.keys(next.changes).length
  config = next
  revision++
  reading = null
  pcm = null
  preview = null
  attributes = data
  lead = null
  if (wired) markWires()
  else
    for (const [j, b] of [...$('types').children].entries()) {
      b.classList.toggle('on', j === i % 3)
      b.setAttribute('aria-pressed', String(j === i % 3))
    }
  hideTools()
  mount(data.geometry, next.cells)
  if (wired && refit && view === 0) look(0)
  const cached = pristine ? assets.records[i] : null
  if (cached) {
    notify('')
    showPacket(decode(cached.adc))
    pcm = new Float32Array(decode(cached.pcm).buffer)
    if (resume && pcm) play()
  } else {
    soundButton.disabled = true
    resetDisplays()
    setDial(data.values.CV.value)
    notify('正在求解电路…', true)
    solve()
  }
}
let preview = null
function hideTools() {
  if (preview) {
    positionJumper(preview)
    preview = null
  }
  $('cvTuner').hidden = true
  $('quick').hidden = true
}
function setJumperDistance(mm) {
  const wire = attributes.geometry.geometry.jumper
  if (!wire) throw Error('请先把蓝线插回 50b')
  if (mm !== null && (!Number.isFinite(mm) || mm < wire.min || mm > wire.max)) throw RangeError('跳线距离超出范围')
  const jumperMm = mm === wire.home ? null : mm
  if (jumperMm === config.jumperMm) return hideTools()
  change({ ...config, jumperMm })
}
function switchTo(index) {
  const next = defaults(index)
  if (Math.floor(index / 3) === Math.floor(config.index / 3) && config.jumperMm != null) {
    next.jumperMm = config.jumperMm
    next.tap = config.tap
    next.cells = config.cells
  }
  change(next)
}
function setOpen(open) {
  change({ ...config, open })
}
function selectTap(tap) {
  if (wired && !attributes.geometry.bench.taps.some(([i]) => i === tap)) return
  change({ ...config, tap })
}
function setValue(id, value) {
  const changes = { ...config.changes }
  if (value == null) delete changes[id]
  else changes[id] = value
  change({ ...config, changes })
}
function wiringChoice(label, enabled, installed, removed) {
  const input = document.createElement('select')
  input.setAttribute('aria-label', label)
  input.add(new Option(installed, 'yes'))
  input.add(new Option(removed, 'no'))
  input.value = enabled ? 'yes' : 'no'
  return input
}
const femto = (pf) => pf == null ? '未接' : (pf * 1000).toFixed(pf < 0.001 ? 2 : 1) + ' fF'
function showCouplings() {
  const panel = $('couplings')
  if (!panel) return
  if (!lead) {
    panel.textContent = '正在计算各导体与次级信号线的互电容…'
    return
  }
  const parts = [
    ['Q2.C 测试线', lead.mutualPF],
    ['探头延长线', lead.extensionPF],
    ['探钩', lead.hookPF],
    ['地夹回线', lead.returnPF],
    ['同轴屏蔽层', lead.shieldPF],
  ]
  panel.replaceChildren()
  for (const [name, value] of parts) {
    const row = document.createElement('span')
    const amount = document.createElement('b')
    amount.textContent = femto(value)
    row.append(name, amount)
    panel.append(row)
  }
}
function editPart(key) {
  const id = { b1: 'Q1', b2: 'Q2', bx: 'QX', cf: 'CF' }[key] || key
  const quick = $('quick'),
    host = $('quickInput')
  hideTools()
  host.replaceChildren()
  quick.querySelector('small')?.remove()
  let apply
  const choices = (title, pairs, selected, install) => {
    $('part').textContent = title
    const input = document.createElement('select')
    input.setAttribute('aria-label', title)
    for (const [value, label] of pairs) input.add(new Option(label, value))
    input.value = String(selected)
    host.append(input)
    apply = () => install(input.value)
  }
  if (wired && ['leadSpacing', 'board', 'jumpHeight'].includes(key)) {
    const input = document.createElement('input')
    input.type = 'number'
    input.min = 1.5
    input.max = 50
    input.step = 0.1
    input.required = true
    input.value = config.leadSpacing
    input.setAttribute('aria-label', 'Q2.C 与次级信号线轴距，毫米')
    $('part').textContent = '次级引线与 Q2.C 测试线间距（mm）'
    const collector = wiringChoice('Q2.C 测试线', config.collectorLead, '接上 Q2.C 测试线', '取下 Q2.C 测试线')
    host.append(input, collector)
    let stopper
    if (attributes.values.Rseries) {
      const ohms = attributes.values.Rseries.value
      stopper = wiringChoice('级间串阻', config.changes.series_bypass, '短接级间电阻', '串入 ' + ohms / 1000 + ' kΩ')
      host.append(stopper)
    }
    const note = document.createElement('small')
    const panel = document.createElement('span')
    panel.id = 'couplings'
    note.append('可调 1.5–50 mm。取下测试线后，仍以原线位为准。', document.createElement('br'), '当前各导体与次级信号线的互电容', panel)
    quick.append(note)
    showCouplings()
    apply = () => {
      if (!input.reportValidity()) return
      const collectorLead = collector.value === 'yes'
      const bypass = stopper?.value === 'yes'
      if (collectorLead === config.collectorLead && input.valueAsNumber === config.leadSpacing && bypass === !!config.changes.series_bypass) return hideTools()
      const changes = { ...config.changes }
      if (bypass) changes.series_bypass = 1
      else delete changes.series_bypass
      change({ ...config, leadSpacing: input.valueAsNumber, collectorLead, changes })
    }
  } else if (wired && key === 'supply') {
    notify(config.cells ? '四节干电池串联' : '20 V 快充 · DP100 输出 6 V')
    return
  } else if (key === 'jumpHeight') {
    const wire = attributes.geometry.geometry.jumper
    if (!wire) return notify('请先把蓝线插回 50b')
    if (view !== 8) look(8)
    const line = document.createElement('div')
    line.id = 'jumper'
    const slider = document.createElement('input')
    slider.type = 'range'
    slider.min = Math.ceil(wire.min * 10) / 10
    slider.max = Math.floor(wire.max * 10) / 10
    slider.step = 0.1
    slider.setAttribute('aria-label', wire.id + ' 中点到磁棒轴线的距离，毫米')
    const label = document.createElement('output')
    $('part').replaceChildren(wire.id + ' 中点到磁棒轴线', label)
    const reset = document.createElement('button')
    reset.type = 'button'
    reset.textContent = '复位'
    line.append(slider, reset)
    host.append(line)
    let mm = config.jumperMm
    const mark = () => {
      const distance = mm ?? wire.home
      slider.value = distance
      label.value = (mm === config.jumperMm ? '' : '预览 · ') + distance.toFixed(2) + ' mm'
      slider.setAttribute('aria-valuetext', label.value)
    }
    const move = (value) => {
      mm = value
      mark()
      preview ??= attributes.geometry.parts.find((p) => p.userData.key === key).args[0]
      positionJumper(previewJumper({ ...config, jumperMm: mm }))
    }
    mark()
    slider.oninput = () => move(slider.valueAsNumber)
    reset.onclick = () => move(null)
    apply = () => setJumperDistance(mm)
  } else if (key === 'supply')
    choices(
      '供电方式',
      [
        [0, 'DP100 · 6 V'],
        [1, '四节干电池'],
      ],
      +config.cells,
      (v) => change({ ...config, cells: v === '1' }),
    )
  else if (key === 'board')
    choices(
      '放大级数',
      [
        [0, '两级'],
        [1, '三级'],
      ],
      +(config.index >= 3),
      (v) => change({ ...defaults((config.index % 3) + 3 * Number(v)), cells: config.cells }),
    )
  else if (key === 'turns' || (key === 'L' && config.index % 3 === 1))
    choices(
      '再生反馈绕组',
      [
        [0, '默认极性'],
        [1, '反接'],
      ],
      +config.flip,
      (v) => change({ ...config, flip: v === '1' }),
    )
  else if (key === 'IFQ' || key === 'ifGain')
    choices(
      '中周输出',
      [
        [0, '次级耦合'],
        [1, '仅谐振'],
      ],
      +config.tank,
      (v) => change({ ...config, tank: v === '1' }),
    )
  else if (key === 'scope' || key === 'probe') {
    const labels = ['L1', 'Q1.C', 'Q2.C', '2AP10 阳极', '检波输出', 'QX.C']
    choices(
      '探头位置 · 10×',
      wired ? attributes.geometry.bench.taps : labels.slice(0, config.index >= 3 ? 6 : 5).map((s, k) => [k, s]),
      config.tap,
      (v) => {
        if (mode.value !== scopeMode) setScopeMode(mode.value)
        const extended = extension?.value === 'yes'
        const longGround = ground?.value === 'yes'
        if (wired && (extended !== config.extension || +v !== config.tap || longGround !== !!config.changes.ground_mm)) {
          const changes = { ...config.changes }
          if (longGround) changes.ground_mm = 500
          else delete changes.ground_mm
          change({ ...config, tap: +v, extension: extended, changes })
        } else if (+v !== config.tap) selectTap(+v)
        else hideTools()
      },
    )
    let extension, ground
    if (wired) {
      extension = wiringChoice('探头接法', config.extension, '尖钩加延长线', '尖钩直连测点')
      host.append(extension)
      if (attributes.values.Rseries) {
        ground = wiringChoice('地夹接法', config.changes.ground_mm, '地夹加长 50 cm', '地夹直连检波地')
        host.append(ground)
      }
    }
    const mode = document.createElement('select')
    mode.setAttribute('aria-label', '示波器显示')
    mode.add(new Option('时域', 'time'))
    for (const [key, low, high] of attributes.spans) mode.add(new Option(spanLabel(low, high), key))
    mode.value = scopeMode
    host.append(mode)
  } else {
    const v = attributes.values[id]
    if (!v) return
    $('part').textContent = id + '  ·  ' + v.unit
    const input = document.createElement('input')
    input.type = 'number'
    input.step = 'any'
    input.min = '0.000000001'
    input.max = '1000000000'
    input.required = true
    input.value = v.value
    input.setAttribute('aria-label', id + ' ' + v.unit)
    host.append(input)
    apply = () => {
      if (!input.reportValidity()) return
      setValue(id, input.valueAsNumber * v.scale)
    }
  }
  $('install').onclick = apply
  quick.hidden = false
}
let dial
function setDial(pf) {
  dial = pf
  $('cvDial').value = pf
  $('cvMark').value = pf.toFixed(2) + ' pF'
  positionDial(pf)
}
$('cvDial').onpointerdown = () => lens.dial(dial, 2)
$('cvDial').oninput = (e) => setDial(lens.dial(+e.target.value, 0))
$('cvMinus').onclick = () => setDial(lens.dial(dial, -1))
$('cvPlus').onclick = () => setDial(lens.dial(dial, 1))
$('cvApply').onclick = () => setValue('CV', dial * 1e-12)
$('cvAuto').onclick = () => setValue('CV', null)
$('quick').onsubmit = (e) => {
  e.preventDefault()
  $('install').click()
}
stage.addEventListener('pointerdown', () => {
  hideTools()
  if (reading) setDial(reading.cv)
})
addEventListener('keydown', (e) => {
  if (!e.repeat && !e.metaKey && !e.ctrlKey && !e.altKey && !e.target.closest('input,select')) {
    if (e.key.toLowerCase() === 'j') editPart('jumpHeight')
    if (e.key.toLowerCase() === 'f') scopeKey('fft')
    if (e.key.toLowerCase() === 's') scopeKey('span')
  }
  if (e.key === 'Escape' || e.key === 'Home') {
    hideTools()
    if (reading) setDial(reading.cv)
    look(0)
  }
})
function markWires() {
  if (!wired) return
  $('gap').textContent = config.collectorLead ? config.leadSpacing + ' mm' : '引线'
  $('pair').hidden = !config.collectorLead
  $('pair').textContent = lead ? femto(lead.mutualPF) : '求场中…'
  $('pair').title = '查看测试线、探头及地夹对次级信号线的互电容'
  showCouplings()
  $('inputNode').textContent = attributes.tap + (attributes.geometry.bench.extension ? ' 延长' : ' 直钩')
  const { connected, link, connection } = attributes.geometry.bench
  $('layout').textContent = assets.fixture.layouts.find(([id]) => id === config.index)[1]
  $('coupler').title = connection + ' · 取下或接回级间电容'
  $('coupler').textContent = connected ? attributes.values[link].value + ' ' + attributes.values[link].unit : '已拔下'
  $('coupler').setAttribute('aria-pressed', String(connected))
}
if (wired) {
  const host = $('types')
  host.setAttribute('aria-label', '实物走线与测点')
  host.innerHTML =
    '<button id="layout" title="切换两级再生或三级直放"></button><button id="gap" title="调整 Q2.C 与次级引线轴距"></button><button id="pair" class="on" title="Q2.C 测试线与次级引线的互电容"></button><button id="coupler" title="级间电容"></button><button id="inputNode" title="切换 10× 探头和 FFT 档位"></button>'
  $('gap').onclick = $('pair').onclick = () => editPart('leadSpacing')
  $('layout').onclick = () => {
    const [index] = assets.fixture.layouts.find(([id]) => id !== config.index)
    const changes = { ...config.changes }
    delete changes.link_open
    delete changes.ground_mm
    delete changes.series_bypass
    change({ ...config, index, tap: assets.fixture.tap, changes })
  }
  $('coupler').onclick = () => setValue('link_open', attributes.geometry.bench.connected ? 1 : null)
  $('inputNode').onclick = () => editPart('scope')
  soundButton.style.display = 'none'
  $('dock').querySelector('.divide').hidden = true
  document.title = 'S9018 · 中波接收工作台'
  setScopeMode('am')
} else [...$('types').children].forEach((b, i) => (b.onclick = () => switchTo(i + (config.index >= 3 ? 3 : 0))))
enableInput({ selectTap, setOpen, editPart, scopeKey, isOpen: () => config.open })
window.bench = Object.freeze({
  get snapshot() {
    return structuredClone({
      config,
      lead,
      reading,
      busy,
      playing,
      revision,
      tap: attributes.tap,
      wiring: attributes.geometry.bench,
      jumper: attributes.geometry.geometry.jumper ?? null,
      scopeMode,
      spectrum: reading && scopeMode !== 'time' ? spectrum() : null,
      view,
      hasAudio: !!pcm,
    })
  },
  switchTo,
  setJumperDistance,
  setScopeMode,
  setValue,
  setOpen,
  selectTap,
  editPart,
  look,
  next() {
    if (!busy) solve()
  },
})
change(config)
look(0, false)
requestAnimationFrame(animate)
