// One WASM module shared by the display and the serial circuit worker.
export function exchange(api, command, data) {
  if (data) {
    const bytes = data instanceof Uint8Array ? data : new TextEncoder().encode(JSON.stringify(data))
    const ptr = api.reserve(bytes.byteLength)
    new Uint8Array(api.memory.buffer, ptr, bytes.byteLength).set(bytes)
  }
  const n = api.request(command)
  const bytes = new Uint8Array(api.memory.buffer, api.address(), Math.abs(n))
  if (n < 0) throw Error(new TextDecoder().decode(bytes))
  return bytes
}
