// An immutable RGBA surface is the only display input exposed to the renderer.
export function bindSurface(ctx, object, redraw) {
  const { width, height } = ctx.canvas
  return (bytes) => {
    if (bytes.byteLength !== 4 * width * height) throw Error('显示帧与表面尺寸不符')
    const rgba = new Uint8ClampedArray(bytes.buffer, bytes.byteOffset, bytes.byteLength)
    ctx.putImageData(new ImageData(rgba, width, height), 0, 0)
    object.material.map.needsUpdate = true
    redraw()
  }
}
