import { exchange } from './transport.js'
let api
onmessage = ({ data: { module, configuration, method, display } }) => {
  try {
    if (module) api = new WebAssembly.Instance(module).exports
    if (configuration) {
      const metadata = exchange(api, 1, configuration)
      if (metadata.length) postMessage({ method: 'geometry', lead: JSON.parse(new TextDecoder().decode(metadata)) })
    }
    if (method === 'capture') exchange(api, 6, display)
    const bytes = exchange(api, method === 'sound' ? 3 : 2).slice()
    postMessage({ method, bytes }, [bytes.buffer])
  } catch (error) {
    postMessage({ method, error: error.message })
  }
}
