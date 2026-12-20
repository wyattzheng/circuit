import { readFileSync, mkdirSync, writeFileSync } from 'node:fs'
const target = process.env.CARGO_TARGET_DIR || 'target'
const text = file => readFileSync(file, 'utf8')
const observations = JSON.parse(text(target + '/s9018-startup.json'))
const distances = JSON.parse(text(target + '/s9018-proximity.json'))
const wasm = readFileSync(target + '/wasm32-unknown-unknown/release/am_bench.wasm').toString('base64')
const transport = text('apps/am-bench/web/transport.js').replace('export function', 'function')
const html = text('apps/am-bench/web/oscillation.html')
  .replace('/*DISTANCES*/', () => JSON.stringify(distances))
  .replace('/*OBSERVATIONS*/', () => JSON.stringify(observations))
  .replace('/*TRANSPORT*/', () => transport)
  .replace('/*MODULE*/', () => wasm)
mkdirSync('dist', { recursive: true })
writeFileSync('dist/S9018-oscillation.html',html)
