import { lightOak } from '../../../packages/view/web/desk.js'
import { bindSurface } from '../../../packages/view/web/surface.js'
import * as T from 'three'
import { OrbitControls } from 'three/addons/controls/OrbitControls.js'
import { RoundedBoxGeometry } from 'three/addons/geometries/RoundedBoxGeometry.js'

const { fixture } = assets
const $ = (x) => document.getElementById(x),
  V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z),
  vec = (p) => (p.isVector3 ? p : V(...p)),
  pi = Math.PI
const world = new T.Scene(),
  camera = new T.PerspectiveCamera(32, 1, 0.5, 4000),
  container = $('space')
let renderer
try {
  renderer = new T.WebGLRenderer({
    canvas: $('stage'),
    antialias: true,
    alpha: true,
    preserveDrawingBuffer: true,
  })
} catch (e) {
  $('alert').hidden = false
  $('alert').textContent = '当前浏览器无法启用 WebGL 2，请在支持硬件加速的浏览器中打开。'
  throw e
}
renderer.setPixelRatio(Math.min(2, devicePixelRatio))
renderer.shadowMap.enabled = true
const controls = new OrbitControls(camera, $('stage'))
controls.zoomToCursor = true
const group = (p = world, pos = [0, 0, 0]) => {
  const g = new T.Group()
  p.add(g)
  g.position.copy(vec(pos))
  return g
}
const desc = (obj, t) => {
  obj.userData.title = t
  return obj
}
const mats = new Map(),
  mat = (c, metal = 0) => {
    if (c.isMaterial) return c
    let k = c + '/' + metal
    if (!mats.has(k))
      mats.set(k, new T.MeshStandardMaterial({ color: c, roughness: metal ? 0.34 : 0.63, metalness: metal }))
    return mats.get(k)
  }
const mesh = (p, geo, c, pos) => {
  let m = new T.Mesh(geo, mat(c))
  p.add(m)
  m.position.copy(vec(pos))
  m.castShadow = true
  m.receiveShadow = true
  return m
}
function box(p, pos, d, c, r = 0) {
  return mesh(p, r ? new RoundedBoxGeometry(...d, 2, r) : new T.BoxGeometry(...d), c, pos)
}
function cylinder(p, pos, r, l, c, ax = 'y', s = 28) {
  let o = mesh(p, new T.CylinderGeometry(r, r, l, s), c, pos)
  if (ax === 'x') o.rotation.z = pi * 0.5
  if (ax === 'z') o.rotation.x = pi * 0.5
  return o
}
const Y = V(0, 1, 0)
function rod(p, a, b, r, c, n = 14) {
  a = vec(a)
  b = vec(b)
  let o = cylinder(p, a.clone().lerp(b, 0.5), r, a.distanceTo(b), c, 'y', n)
  o.quaternion.setFromUnitVectors(Y, b.clone().sub(a).normalize())
  return o
}
const cyl = (p, curve, r, c, n = 48, s = 9) => mesh(p, new T.TubeGeometry(curve, n, r, s, false), c, [0, 0, 0])
function tube(p, path, r, c, t = '', n = 48) {
  const curve = new T.CatmullRomCurve3(path.map(vec))
  let o = cyl(p, curve, r, c, n)
  o.userData.curve = curve
  if (t) desc(o, t)
  return o
}
// The spacing readout refers to the field solver's actual piecewise-linear
// centrelines. A smoothing spline can move them by several millimetres.
function wire(parent, path, r, color) {
  const g = group(parent)
  for (let i = 1; i < path.length; i++) {
    rod(g, path[i - 1], path[i], r, color)
    if (i + 1 < path.length) mesh(g, new T.SphereGeometry(r, 12, 8), color, path[i])
  }
  return g
}
function clear(g) {
  g.traverse((x) => {
    if (x.geometry) x.geometry.dispose()
    if (x.material?.map) {
      x.material.map.dispose()
      x.material.dispose()
    }
  })
  g.clear()
}
function tex(w, h) {
  let cv = document.createElement('canvas')
  cv.width = w
  cv.height = h
  return cv.getContext('2d')
}
const mapped = (ctx, basic = false) => {
  let map = new T.CanvasTexture(ctx.canvas)
  map.colorSpace = T.SRGBColorSpace
  map.anisotropy = 8
  return new (basic ? T.MeshBasicMaterial : T.MeshStandardMaterial)({ map })
}
function decal(g, pos, w, d, ctx, lit = false) {
  const o = mesh(g, new T.PlaneGeometry(w, d), mapped(ctx, lit), pos)
  o.rotation.x = -pi / 2
  o.castShadow = false
  return o
}
function lettering(g, pos, w, d, t, c = '#fcffff', bg = '#253344') {
  const a = tex(512, 128)
  a.fillStyle = bg
  a.fillRect(0, 0, 512, 128)
  a.font = 'bold 94px Arial'
  a.fillStyle = c
  a.textAlign = 'center'
  a.fillText(t, 256, 100, 500)
  return decal(g, pos, w, d, a)
}
const steel = mat(0xcdd4d6, 0.45),
  copper = mat(0xe47632, 0.34),
  gold = mat(0xeeb654, 0.35),
  black = 0x1b2330,
  ink = 0x293343,
  red = 0xdc3935,
  cream = 0xf2eee1
world.add(new T.HemisphereLight(0xf8fbff, 0x9eafbd, 1.58))
const sun = new T.DirectionalLight(0xfff1da, 2.06)
sun.position.set(-155, 380, -132)
sun.castShadow = true
Object.assign(sun.shadow.camera, { left: -260, right: 260, top: 200, bottom: -200, near: 10, far: 780 })
sun.shadow.mapSize.set(2048, 2048)
sun.shadow.normalBias = 0.11
sun.shadow.bias = -0.0002
world.add(sun)
let fill = new T.DirectionalLight(0xbadcff, 1.08)
fill.position.set(84, 120, 230)
world.add(fill)
const floor = box(world, [0, -2, 0], [3600, 4, 3600], 0x142638)
floor.castShadow = false
lightOak({ floor, world, sun, fill, renderer })
const pitch = fixture.board.pitch,
  X = (i) => (i - (fixture.board.columns + 1) / 2) * pitch,
  top = fixture.board.top
const rowZ = { a: 6, b: 5, c: 4, d: 3, e: 2, f: -2, g: -3, h: -4, i: -5, j: -6, '+': -9, '-': 9 }
const board = desc(group(), '830 孔面包板 · 2.54 mm 孔距\n每列 a–e、f–j 分别连通，两组电源轨均按整条连续处理。')
box(board, [0, 4.3, 0], [fixture.board.width, 8.6, fixture.board.depth], 0xd4d9d7, 1)
const prefix = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j']
const bctx = tex(3320, 1100)
bctx.scale(20, 20)
bctx.translate(83, 27.5)
bctx.fillStyle = '#f2f3ec'
bctx.fillRect(-83, -27.5, 166, 55)
function hole(x, z) {
  bctx.fillStyle = '#bdc3c0'
  bctx.fillRect(x - 0.89, z - 0.89, 1.78, 1.78)
  bctx.fillStyle = '#fcfdfa'
  bctx.fillRect(x - 0.85, z + 0.46, 1.7, 0.45)
  bctx.fillStyle = '#3f4b52'
  bctx.fillRect(x - 0.54, z - 0.54, 1.08, 1.08)
}
function type(x, z, t, col = '#607383', size = 1.6) {
  bctx.fillStyle = col
  bctx.font = 'bold ' + size + 'px Arial'
  bctx.textAlign = 'center'
  bctx.fillText(t, x, z + 0.52)
}
for (const pt of fixture.board.holes) hole(...pt)
for (let i = 1; i <= fixture.board.columns; i++) {
  if (i === 1 || i % 5 === 0 || i === 63) for (let s of [-1, 1]) type(X(i), 17.39 * s, i)
}
for (let s of [-1, 1]) {
  for (let r of prefix) type(81.2 * s, rowZ[r] * pitch, r)
  for (let sign of [-1, 1]) {
    const z = (sign === -1 ? 9 : 8) * s * pitch,
      co = sign * s === 1 ? '#e84c45' : '#1974cb'
    type(-80, z, sign * s === 1 ? '+' : '−', co, 2.4)
    type(80, z, sign * s === 1 ? '+' : '−', co, 2.4)
    bctx.fillStyle = co
    bctx.fillRect(-77, z + (sign === -1 ? 2 : -1.55) * s, 154, 0.38)
  }
  bctx.fillStyle = '#c6cecd'
  bctx.fillRect(-83, s * 18.4, 166, 0.23)
}
decal(board, [0, top, 0], 166, 55, bctx)
box(board, [0, 9.02, 0], [165, 0.04, 4.7], 0xbcc5c8)
for (let z of [-2.22, 2.22]) box(board, [0, 9.1, z], [165, 0.2, 0.4], 0xa3abad)
const secondaryTurns = fixture.rod.secondary
const antenna = desc(
  group(world, [0, 12, -68]),
  '铁氧体磁棒 · 直径 10 mm，长 200 mm\n初级 63 匝，次级 ' + secondaryTurns + ' 匝',
)
cylinder(antenna, [0, 0, 0], fixture.rod.diameter / 2, fixture.rod.length, 0x3b414c, 'x', 48)
for (let s of [-1, 1]) {
  box(antenna, [s * 82, -8, 0], [8, 8, 14], 0x34475a, 1)
  cylinder(antenna, [s * 82, 0, 0], 5.6, 7, ink, 'x')
}
for (const [start, count, step, col, id] of [
  [-12.6, fixture.rod.primary, 0.4, copper, 'L1 · 63 匝'],
  [fixture.rod.secondaryStart ?? 22, secondaryTurns, 0.4, 0x24b383, 'L2 · ' + secondaryTurns + ' 匝'],
]) {
  cylinder(antenna, [start + (count * step) / 2, 0, 0], 5.34, count * step + 2, 0x825335, 'x')
  const points = []
  for (let k = 0; k <= count * 24; k++) {
    let u = (2 * pi * k) / 24
    points.push(V(start + (step * k) / 24, 5.73 * Math.sin(u), 5.73 * Math.cos(u)))
  }
  desc(tube(antenna, points, 0.19, col, '', count * 24, 7), id)
}
const capG = desc(group(world, [-125, 32, -17]), '空气可变电容 · 22 至 365 pF\n定片接 LC 热端，动片与机架接地。')
const blades = group(capG),
  hub = group(capG),
  rotor = desc(group(capG), '动片组 · 接 GND，调节电容时旋转')
for (let s of [-1, 1]) {
  box(capG, [s * 19, -3, 0], [2.2, 54, 48], steel, 1.2)
  box(capG, [s * 19, -30.5, 0], [8, 3, 51], ink, 0.6)
  cylinder(capG, [s * 21, 0, 0], 6.6, 2.5, gold, 'x')
  for (let k of [-1, 1]) for (let j of [-1, 1]) cylinder(capG, [s * 20, k * 19, j * 19], 1.9, 2.6, ink, 'x')
}
cylinder(capG, [-8, 0, 0], 3.4, 67, gold, 'x')
for (let j of [-1, 1]) {
  cylinder(capG, [0, -13, j * 16], 0.84, 44, gold, 'x')
  for (let s of [-1, 1]) cylinder(capG, [19.2 * s, -13, j * 16], 2.34, 4.6, 0x805839, 'x')
}
rod(capG, [21, -13, -16], [21, -13, -13], 0.85, gold)
rod(capG, [19, -13, 13], [22, -13, 13], 1, steel)
function plate(g, x, r, c) {
  const sh = new T.Shape()
  sh.moveTo(-r, 0)
  sh.absarc(0, 0, r, pi, 2 * pi, false)
  if (g === blades) {
    sh.lineTo(5, 0)
    sh.absarc(0, 0, 5, 0, -pi, true)
  }
  sh.lineTo(-r, 0)
  const o = mesh(g, new T.ExtrudeGeometry(sh, { depth: 0.49, bevelEnabled: false, curveSegments: 22 }), c, [x, 0, 0])
  o.rotation.y = pi / 2
}
for (let i = 0; i < 17; i++) {
  plate(blades, -16 + i * 1.98, 22, steel)
  if (i !== 16) plate(rotor, -15 + i * 1.98, 19.6, mat(0xc3cdd4, 0.53))
}
cylinder(hub, [-39, 0, 0], 13, 14, ink, 'x', 46)
for (let j = 0; j < 36; j++)
  cylinder(hub, [-39, 13 * Math.cos((j * pi) / 18), 13 * Math.sin((j * pi) / 18)], 0.45, 13, 0x556277, 'x', 7)
box(hub, [-46.3, 7, 0], [1, 9, 1.4], cream)
const ps = desc(group(), 'DP100 · 可调直流电源\nUSB-C 墙充输入，红线接正轨，黑线接负轨。')
box(ps, [0, 12, 0], [99, 24, 49], 0x182430, 4)
box(ps, [0, 13, 0], [90, 23, 49.3], ink, 2)
for (let x of [-46, 46]) box(ps, [x, 12, 0], [6, 24, 49.7], 0x0c131e, 2)
const lcd = tex(fixture.supply.width, fixture.supply.height)
const display = decal(ps, [-15, 24.65, 0], 52, 26, lcd, true)
display.material.map.magFilter = T.NearestFilter
const cells = desc(group(world), '四节串联电池 · 内阻与负载共同决定端电压')
box(cells, [9, 5, 0], [83, 10, 66], ink, 3)
for (let i = 0; i < 4; i++) {
  const z = (i - 1.5) * 15,
    s = i % 2 ? -1 : 1
  cylinder(cells, [2, 14, z], 7, 48, 0x315875, 'x')
  cylinder(cells, [2 + s * 20, 14, z], 7.1, 8, 0xdd9353, 'x')
  cylinder(cells, [2 + s * 25, 14, z], 2.8, 2, steel, 'x')
  lettering(cells, [2, 21.12, z], 26, 6, i % 2 ? '+   AA   -' : '-   AA   +')
}
for (let z of [-11, 11]) cylinder(cells, [56, 13, z], 4, 22, z < 0 ? red : black, 'x')
for (let i = 0; i < 4; i++) box(ps, [18, 25.7, i * 9 - 13.5], [7, 2.5, 6.4], i === 0 ? 0xd44536 : 0x7495aa, 1)
for (let z of [-10, 10]) {
  cylinder(ps, [33, 25, z], 7, 4, black)
  cylinder(ps, [33, 27, z], 5.5, 1.2, steel)
}
for (let z of [-11, 11]) {
  cylinder(ps, [51, 13, z], 6, 6, z < 0 ? red : black, 'x')
  cylinder(ps, [56, 13, z], 3.6, 6, gold, 'x')
  cylinder(ps, [62, 13, z], 4, 11, z < 0 ? red : black, 'x')
}
for (let j = 0; j < 12; j++) box(ps, [j * 4 - 32, 12, 24.7], [2, 9, 0.6], 0x101821)
const model = assets.wired ? 'ZT706S' : 'ZT-703S'
const scope = desc(group(world, [155, 0, 1]), 'ZOYI ' + model + ' · 单通道示意\n屏幕显示解算出的液晶透光分布。')
box(scope, [0, 17, 0], [86, 34, 166], 0xb72d2d, 6)
box(scope, [0, 24, 0], [81, 26, 159], 0x25303c, 4)
for (let x of [-40, 40]) for (let z of [-63, 63]) box(scope, [x, 20, z], [9, 33, 36], red, 3.3)
box(scope, [0, 37, -38], [70, 2, 56], 0x111923, 1)
const screen = tex(fixture.scope.width, fixture.scope.height),
  screenObj = decal(scope, [0, 38.12, -38], 66, 49.5, screen, true)
own(screenObj, 'scope:screen')
screenObj.material.map.magFilter = T.NearestFilter
lettering(scope, [0, 37.2, -72], 51, 5, 'ZOYI    ' + model)
for (const [i, label] of ['PROBE', 'TIME', 'SPAN', 'FFT'].entries()) {
  const x = i * 17 - 25.5
  const key = own(group(scope, [x, 38, -3]), 'scope:' + label.toLowerCase())
  const gold = i === 3
  box(key, [0, 0, 0], [13, 3.8, 6.8], gold ? 0xf3bc44 : 0x637183, 1.3)
  lettering(key, [0, 1.94, 0], 10.4, 3.9, label, gold ? '#20262d' : '#ffffff', gold ? '#f3bc44' : '#637183')
  box(scope, [x, 38, 7], [13, 3.8, 6.8], i === 0 ? red : 0x637183, 1.3)
}
cylinder(scope, [0, 37, 34], 21, 3, black)
cylinder(scope, [0, 40, 34], 16, 5, 0x445065)
let knob = box(scope, [0, 44, 34], [12, 7, 32], ink, 2)
knob.rotation.y = -0.63
box(scope, [6.8, 47.55, 24.5], [1.8, 0.5, 4], cream).rotation.y = -0.63
for (let i = 0; i < 4; i++) {
  let x = i * 18 - 27
  cylinder(scope, [x, 37, 65], 5.8, 3, i === 2 ? black : red)
  cylinder(scope, [x, 39, 65], 3.4, 2, 0x0b1523)
}
for (let x of [-17, 17]) cylinder(scope, [x, 22, -87], 6, 12, steel, 'z')
const probeG = group()
const loopGold = mat(0xffbf4a, 0.3),
  clipMetal = mat(0xd6dce0, 0.78)
function probe(shape) {
  clear(probeG)
  const { g, t, path, hook, end } = shape
  probeG.userData.clipZ = Math.max(...path.map((p) => p[2]))
  const at = (s) => vec(t).addScaledVector(vec(hook.at(-1)).sub(vec(t)).normalize(), s)
  const jawAt = (s) => vec(g).addScaledVector(vec(end).sub(vec(g)).normalize(), s)
  const pr = group(probeG)
  if (shape.coax) wire(pr, hook, 0.32, loopGold)
  else tube(pr, hook, 0.34, loopGold, '探针金属弯钩 · 输入端')
  for (const [a, b, r, c] of [
    [3, 6, 0.75, clipMetal],
    [5, 16, 1.65, ink],
    [14, 16, 1.75, 0xebb72d],
    [16, 22, 3.3, 0x546678],
    [17.5, 19, 3.45, clipMetal],
    [22, 25, 5.3, black],
    [25, 60, 3.4, ink],
    [41, 46, 3.6, 0xeab03a],
    [60, 70, 2.5, black],
  ])
    rod(pr, at(a), at(b), r, c, 24)
  for (let j = 0; j < 5; j++) rod(pr, at(49 + 2 * j), at(50 + 2 * j), 3.7, black)
  const v = at(70)
  if (shape.coax) wire(pr, shape.coax, 1.42, black)
  else
    tube(
      pr,
      [v, at(83).add(V(0, 7, -9)), [84, 74, -43], [116, 39, -106], [139, 22, -117], [138, 22, -91]],
      1.42,
      black,
      'CH1 同轴电缆 · 屏蔽段',
      100,
    )
  const clip = group(probeG)
  const offset = (z, d) => jawAt(z).add(V(d, 0, 0))
  for (let d of [-1, 1]) {
    tube(
      clip,
      [offset(-0.25, d * 0.64), offset(3, d * 1.06), offset(7, d * 1.76), offset(11, d * 0.6), offset(15, -d * 1.35)],
      0.62,
      clipMetal,
    )
    for (let j = 0; j < 5; j++)
      rod(clip, offset(1 + j, d * (0.81 + 0.13 * j)), offset(1 + j, d * 0.38), 0.23, clipMetal)
    rod(clip, offset(12, d * 1.05), offset(17, d * 2.8), 1.5, ink)
  }
  rod(clip, jawAt(10).add(V(0, -1.9, 0)), jawAt(10).add(V(0, 1.9, 0)), 1.1, steel)
  rod(clip, jawAt(13), jawAt(22), 2.55, black)
  rod(clip, jawAt(21), end, 1.45, ink)
  if (shape.coax) wire(clip, path, 0.75, black)
  else tube(clip, path, 0.74, black, 'CH1 地夹回线 · 与示波器输入地相连', 90)
}
const components = group()
const desk = group()
desk.add(components, capG, antenna, board, ps, cells, probeG)
function own(g, k) {
  g.userData.key = k
  return g
}
function place(parent, items) {
  const draw = {
    group,
    wire,
    rod,
    box,
    tube,
    cylinder,
    lettering,
    marker: (g, pt) => mesh(g, new T.SphereGeometry(1.05, 16, 12), gold, pt),
  }
  for (const o of items) {
    const a = o.args.map((x) => (x?.metal != null ? mat(x.color, x.metal) : x))
    const child = draw[o.type](parent, ...a)
    Object.assign(child.rotation, o.rotation)
    for (const k of ['title', 'key']) if (o.userData[k]) child.userData[k] = o.userData[k]
    place(child, o.children)
  }
}

function mount(data, isCells) {
  clear(components)
  antenna.position.fromArray(data.antennaPosition ?? [0, 12, -68])
  capG.position.fromArray(data.capacitorPosition ?? [-125, 32, -17])
  scope.position.fromArray(data.scopePosition ?? [155, 0, 1])
  ps.rotation.y = data.powerYaw ?? 0
  display.rotation.z = ps.rotation.y
  ps.position.fromArray(data.power)
  cells.position.copy(ps.position)
  ps.visible = !isCells
  cells.visible = isCells
  antenna.rotation.y = data.rot
  place(components, data.parts)
  probe(data.shape)
  renderer.shadowMap.needsUpdate = true
  draw()
}
export function positionJumper(path) {
  const wire = components.children.find((part) => part.userData.key === 'jumpHeight')
  const { tubularSegments, radius, radialSegments } = wire.geometry.parameters
  const curve = new T.CatmullRomCurve3(path.map(vec))
  wire.geometry.dispose()
  wire.geometry = new T.TubeGeometry(curve, tubularSegments, radius, radialSegments, false)
  wire.userData.curve = curve
  renderer.shadowMap.needsUpdate = true
  draw()
}
function positionDial(cv) {
  rotor.rotation.x = hub.rotation.x = (pi * (365 - cv)) / 343
  renderer.shadowMap.needsUpdate = true
  draw()
}

let scheduled = false
for (const [group, key] of [
  [capG, 'cv'],
  [antenna, 'L'],
  [ps, 'supply'],
  [cells, 'supply'],
  [scope, 'scope'],
  [probeG, 'probe'],
  [board, 'board'],
])
  own(group, key)
function draw() {
  if (scheduled) return
  scheduled = true
  requestAnimationFrame(() => {
    scheduled = false
    renderer.render(world, camera)
  })
}

const showScope = bindSurface(screen, screenObj, draw)
const showSupply = bindSurface(lcd, display, draw)
function resetDisplays() {
  for (const [ctx, obj] of [
    [screen, screenObj],
    [lcd, display],
  ]) {
    ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height)
    obj.material.map.needsUpdate = true
  }
  draw()
}
export {
  showScope,
  showSupply,
  resetDisplays,
  mount,
  positionDial,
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
}
