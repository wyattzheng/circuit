// Camera and hit-test adapter. The Rust framing code only consumes placement attributes.
import * as T from 'three'
import { lens } from './runtime.js'
import {
  $,
  V,
  vec,
  pi,
  ps,
  container,
  controls,
  renderer,
  camera,
  draw,
  components,
  capG,
  antenna,
  cells,
  scope,
  probeG,
  board,
} from './scene.js'
export let view = 0
let poseTicket = 0
const stage = $('stage'),
  dock = $('dock')
export function look(index, animate = true) {
  const w = container.clientWidth,
    h = container.clientHeight
  if (!w || !h) return
  const bottom =
    index === 8
      ? Math.min(h * 0.52, h - dock.getBoundingClientRect().top + 116)
      : Math.min(h * 0.26, h - dock.getBoundingClientRect().top + 8)
  const aspect = w / (h - bottom)
  const half = Math.tan((13 * pi) / 180)
  const target = V(),
    eye = V()
  if (index === 0) {
    const ptr = lens.overview(aspect, ps.position.x, scope.position.x, probeG.userData.clipZ)
    const pose = new Float64Array(lens.memory.buffer, ptr, 6)
    eye.fromArray(pose)
    target.fromArray(pose, 3)
  } else {
    const [center, axis, width, height] = [
      null,
      [[0, 13, 1], [0.03, 1, 0.62], 192, 112],
      [[0, 10, 0], [0, 1, 0.001], 185, 90],
      [antenna.position, [0.18, 0.75, 1], 226, 93],
      [[56, 16, 7], [0.14, 0.8, 1], 76, 64],
      [scope.position.clone().add(V(0, 38, -39)), [0, 1, 0.025], 94, 77],
      [capG.position, [-0.48, 0.75, 1], 99, 91],
      [ps.position.clone().add(V(0, 12, 0)), [0.08, 1, 0.45], 145, 85],
      [[30, 14, -22], [0.04, 1, 0.34], 106, 120],
    ][index]
    target.copy(vec(center))
    eye.copy(target).addScaledVector(vec(axis).normalize(), (Math.max(width / aspect, height) / (2 * half)) * 1.055)
  }
  view = index
  const ticket = ++poseTicket
  const from = camera.position.clone(),
    at = controls.target.clone()
  camera.fov = (360 / pi) * Math.atan((half * h) / (h - bottom))
  camera.setViewOffset(w, h, 0, bottom / 2, w, h)
  const start = performance.now()
  const duration = animate && !matchMedia('(prefers-reduced-motion: reduce)').matches ? 350 : 0
  function fit(now) {
    if (ticket !== poseTicket) return
    const t = duration ? Math.min(1, (now - start) / duration) : 1
    const progress = t * t * (3 - 2 * t)
    controls.target.lerpVectors(at, target, progress)
    camera.position.lerpVectors(from, eye, progress)
    controls.update()
    draw()
    if (t < 1) requestAnimationFrame(fit)
  }
  fit(start)
}
function resize() {
  renderer.setPixelRatio(Math.min(2, devicePixelRatio))
  renderer.setSize(container.clientWidth, container.clientHeight, false)
  look(view, false)
}
new ResizeObserver(resize).observe(container)
controls.addEventListener('change', draw)
controls.addEventListener('start', () => {
  poseTicket++
})
controls.enablePan = true
controls.maxDistance = 2000
controls.minDistance = 38
controls.maxPolarAngle = 1.3
controls.rotateSpeed = 0.72
controls.screenSpacePanning = true

const ray = new T.Raycaster(),
  pointer = new T.Vector2()
function hit(e) {
  const r = stage.getBoundingClientRect()
  pointer.set((2 * (e.clientX - r.left)) / r.width - 1, 1 - (2 * (e.clientY - r.top)) / r.height)
  // A pointer event may precede the render scheduled by a camera move.
  camera.updateMatrixWorld()
  ray.setFromCamera(pointer, camera)
  for (const { object, uv } of ray.intersectObjects(
    [components, capG, antenna, ps, cells, scope, probeG, board],
    true,
  )) {
    let key = '',
      visible = true
    for (let o = object; o; o = o.parent) {
      if (!o.visible) visible = false
      key = key || o.userData.key
    }
    if (visible && key) return { key, u: uv?.x }
  }
}
export function enableInput({ selectTap, setOpen, editPart, scopeKey, isOpen }) {
  function equip(key, u) {
    if (!key) {
      look(0)
      return
    }
    if (key.startsWith('scope:')) {
      scopeKey(key.slice(6), u)
      return
    }
    if (key === 'cv') {
      if (view !== 6) look(6)
      $('cvTuner').hidden = false
      return
    }
    if (key.startsWith('@')) {
      selectTap(Number(key.slice(1)))
      return
    }
    if (key === 'plugDepth') {
      setOpen(!isOpen())
      return
    }
    const focus = { scope: 5, board: 1, D1: 4, supply: 7, L: 3, cv: 6, probe: 4 }[key]
    if (focus && view !== focus) {
      look(focus)
      return
    }
    if (key === 'D1') {
      look(0)
      return
    }
    editPart(key)
  }

  const pressed = new Set()
  let down, plug
  stage.addEventListener(
    'pointerdown',
    (e) => {
      pressed.add(e.pointerId)
      if (pressed.size > 1 || e.button !== 0) {
        down = null
        plug = null
        return
      }
      const { key, u } = hit(e) || {}
      down = { x: e.clientX, y: e.clientY, id: e.pointerId, key, u }
      if (key !== 'plugDepth') return
      e.stopImmediatePropagation()
      stage.setPointerCapture(e.pointerId)
      plug = { ...down, depth: isOpen() ? -6 : 4 }
    },
    true,
  )
  stage.addEventListener(
    'pointermove',
    (e) => {
      if (plug && e.pointerId === plug.id) {
        e.stopImmediatePropagation()
        const dy = e.clientY - plug.y
        if (Math.abs(dy) < 4 && !plug.moved) return
        plug.moved = true
        const depth = Math.max(-6, Math.min(4, plug.depth + Math.round(dy / 6)))
        if (depth <= 1 !== isOpen()) setOpen(depth <= 1)
      } else if (!e.buttons && e.pointerType === 'mouse') {
        stage.style.cursor = hit(e) ? 'pointer' : 'grab'
      }
    },
    true,
  )
  for (const type of ['pointercancel', 'pointerup'])
    stage.addEventListener(
      type,
      (e) => {
        pressed.delete(e.pointerId)
        if (!down || down.id !== e.pointerId) return
        if (plug) e.stopImmediatePropagation()
        if (type === 'pointerup' && !plug?.moved && Math.hypot(e.clientX - down.x, e.clientY - down.y) < 5)
          equip(down.key, down.u)
        down = null
        plug = null
      },
      true,
    )
  resize()
}
