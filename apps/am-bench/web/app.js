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
  if (low) return 'FFT · ' + (high + low) / 2000 + ' ± ' + (high - low) / 2000 + ' kHz'
  return 'FFT · 0–' + (high >= 1e6 ? high / 1e6 + ' MHz' : high / 1e3 + ' kHz')
}
let scopeMode = 'time',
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
let config = defaults(0),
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
  for (let i = 0; i < pcm.length; i++)
    channel[i] = level * pcm[i] * Math.min(1, i / 120, (pcm.length - i - 1) / 120)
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
  soundButton.disabled = false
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
  for (const [j, b] of [...$('types').children].entries()) {
    b.classList.toggle('on', j === i % 3)
    b.setAttribute('aria-pressed', String(j === i % 3))
  }
  hideTools()
  mount(data.geometry, next.cells)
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
  if (mm !== null && (!Number.isFinite(mm) || mm < wire.min || mm > wire.max))
    throw RangeError('跳线距离超出范围')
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
  change({ ...config, tap })
}
function setValue(id, value) {
  const changes = { ...config.changes }
  if (value == null) delete changes[id]
  else changes[id] = value
  change({ ...config, changes })
}
function editPart(key) {
  const id = { b1: 'Q1', b2: 'Q2', bx: 'QX', cf: 'CF' }[key] || key
  const quick = $('quick'),
    host = $('quickInput')
  hideTools()
  host.replaceChildren()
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
  if (key === 'jumpHeight') {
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
      labels.slice(0, config.index >= 3 ? 6 : 5).map((s, k) => [k, s]),
      config.tap,
      (v) => {
        if (mode.value !== scopeMode) setScopeMode(mode.value)
        if (+v !== config.tap) selectTap(+v)
        else hideTools()
      },
    )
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
;[...$('types').children].forEach((b, i) => (b.onclick = () => switchTo(i + (config.index >= 3 ? 3 : 0))))
enableInput({ selectTap, setOpen, editPart, scopeKey, isOpen: () => config.open })
window.bench = Object.freeze({
  get snapshot() {
    return structuredClone({
      config,
      reading,
      busy,
      playing,
      revision,
      tap: attributes.tap,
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
