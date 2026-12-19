// Bind an immutable display snapshot to a 3D texture and its optional magnifier.
// The view never receives the controller, ADC samples, row clock or source words.
function bindSurface(description,texture,object,monitor,redraw){
  return function present({w,h,rgb}){
    if(w!==description.width||h!==description.height||rgb.length!==4*w*h)
      throw Error('显示帧与表面尺寸不符')
    const pixels=new ImageData(rgb,w,h)
    texture.putImageData(pixels,0,0)
    monitor?.getContext('2d').putImageData(pixels,0,0)
    object.material.map.needsUpdate=true
    redraw()
  }
}
