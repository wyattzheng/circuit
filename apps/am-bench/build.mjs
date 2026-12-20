// Everything needed by a file:// tab is in this document, including the worker.
import { readFileSync, renameSync, writeFileSync } from 'node:fs'
import { buildSync } from 'esbuild'
import { join } from 'node:path'
const web = (file) => join('apps/am-bench/web', file)
const text = (file) => readFileSync(file, 'utf8')
const bin = (file) => readFileSync(file).toString('base64')
const target = process.env.CARGO_TARGET_DIR || 'target'
const bundle = (entry) =>
  buildSync({
    entryPoints: [web(entry)],
    bundle: true,
    write: false,
    minify: true,
    legalComments: 'none',
    target: 'es2022',
    loader: { '.glsl': 'text' },
  }).outputFiles[0].text
const wired = process.argv.includes('--wired')
const records = wired
  ? []
  : Array.from({ length: 6 }, (_, i) => {
      const get = (ext) => bin(join(target, 'am-records', i + '.' + ext))
      return { adc: get('adc'), pcm: get('pcm') }
    })
const fixture = JSON.parse(text(0))
const assets = {
  wired,
  fixture,
  wasm: bin(join(target, 'wasm32-unknown-unknown/release/am_bench.wasm')),
  worker: bundle('worker.js'),
  records,
}
const script = 'const assets=' + JSON.stringify(assets) + ';\n' + bundle('app.js')
const html =
  '<!doctype html><html lang="zh-CN"><meta charset="utf-8"><title>中波收音机工作台</title><meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"><body>' +
  text(web('stage.html')) +
  text(web('shell.html')) +
  '<script>/*' +
  text('node_modules/three/LICENSE') +
  '*/\n' +
  script.replaceAll('</script', '<\\/script') +
  '</script></body></html>'
const base = wired ? 'dist/am-bench' : 'dist/am-comparison'
writeFileSync(base + '.tmp', html)
renameSync(base + '.tmp', base + '.html')
