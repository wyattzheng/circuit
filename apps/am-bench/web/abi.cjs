const bytes=Uint8Array.from(atob('__CIRCUIT_WASM__'),c=>c.charCodeAt(0))
module.exports=new WebAssembly.Instance(new WebAssembly.Module(bytes)).exports
