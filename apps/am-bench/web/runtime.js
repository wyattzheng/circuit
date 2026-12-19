import { exchange } from './transport.js'
export const decode = (base64) => Uint8Array.from(atob(base64), (c) => c.charCodeAt(0))
export const moduleWasm = new WebAssembly.Module(decode(assets.wasm))
export const lens = new WebAssembly.Instance(moduleWasm).exports
export function inspect(config) {
  return JSON.parse(new TextDecoder().decode(exchange(lens, 0, config)))
}
export const previewJumper = (config) => JSON.parse(new TextDecoder().decode(exchange(lens, 8, config)))
// The application transports the opaque capture. Rust owns sample interpretation.
export function present(packet) {
  const bytes = exchange(lens, 4, packet)
  const [cv, gain, seq, vdd, vin, volts, amps, logic, cc, vc1, vc2, samples, rate] = new Float64Array(
    bytes.buffer,
    bytes.byteOffset,
    13,
  )
  const offset = 13 * 8
  const split = offset + assets.fixture.supply.width * assets.fixture.supply.height * 4
  return {
    reading: { cv, gain, seq, vdd, vin, volts, amps, logic, cc, vc1, vc2, samples, rate },
    supply: bytes.subarray(offset, split),
    scope: bytes.subarray(split),
  }
}
export const refresh = () => exchange(lens, 5)
export const selectDisplay = (display) => exchange(lens, 6, display)
export const spectrum = () => JSON.parse(new TextDecoder().decode(exchange(lens, 7)))
