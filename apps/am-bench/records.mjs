// Rebuild only on changes to the Rust models, wiring, source programmes or
// numerical dependencies. The renderer never supplies a solved waveform.
import { createHash } from 'node:crypto'
import { spawnSync } from 'node:child_process'
import { join, resolve } from 'node:path'
import {
  existsSync,
  readFileSync,
  readdirSync,
  mkdirSync,
  renameSync,
  statSync,
  writeFileSync,
} from 'node:fs'
const target = resolve(process.env.CARGO_TARGET_DIR || 'target')
const cache = join(target, 'am-records')
const digest = createHash('sha256')
function add(path) {
  if (statSync(path).isDirectory()) {
    for (const name of readdirSync(path).sort()) add(join(path, name))
  } else if (!path.endsWith('.md') && !path.endsWith('web.rs')) {
    digest.update(path).update(readFileSync(path))
  }
}
for (const p of [
  'Cargo.toml',
  'apps/am-bench/Cargo.toml',
  'packages/core/Cargo.toml',
  'packages/solver/Cargo.toml',
  'packages/elements/Cargo.toml',
  'Cargo.lock',
  'rust-toolchain.toml',
  'packages/core/src',
  'packages/elements/src',
  'packages/solver/src',
  'apps/am-bench/src',
  'apps/am-bench/fixtures',
  'apps/am-bench/programs',
  'apps/am-bench/examples/listen.rs',
  'apps/am-bench/examples/acquire.rs',
])
  add(p)
const version = digest.digest('hex')
mkdirSync(cache, { recursive: true })
const run = (program, args) => {
  const p = spawnSync(program, args, {
    stdio: 'inherit',
    env: { ...process.env, BENCH_CACHE: cache, PCM_SAMPLES: '65536' },
  })
  if (p.error) throw p.error
  if (p.status !== 0) throw Error('Failed to run ' + program)
}
for (const [example, extension, size] of [
  ['acquire', 'adc', 151288],
  ['listen', 'pcm', 262144],
]) {
  const stamp = join(cache, example + '.sha256')
  const key = createHash('sha256').update(version)
  const files = Array.from({ length: 6 }, (_, i) => join(cache, i + '.' + extension))
  function checksum() {
    const h = key.copy()
    for (const name of files) {
      if (!existsSync(name) || statSync(name).size !== size) return null
      h.update(readFileSync(name))
    }
    return h.digest('hex')
  }
  if (existsSync(stamp) && readFileSync(stamp, 'utf8') === checksum()) continue
  run('cargo', [
    'run',
    '--locked',
    '--release',
    '-p',
    'am-bench',
    '--example',
    example,
    '--',
    '0',
    '1',
    '2',
    '3',
    '4',
    '5',
  ])
  const value = checksum()
  if (!value) throw Error('Incomplete ' + example + ' records')
  writeFileSync(stamp + '.tmp', value)
  renameSync(stamp + '.tmp', stamp)
}
