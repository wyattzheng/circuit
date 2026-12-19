// Compatibility boundary for the existing five-pin TFTArray and row controller.
// The caller owns each checkpoint. No display state is shared between instruments.
const moduleBytes=Uint8Array.from(atob('__PANEL_WASM__'),ch=>ch.charCodeAt(0))
const panelApi=new WebAssembly.Instance(new WebAssembly.Module(moduleBytes)).exports

function exchange(w,h,words,options,previous,clock,interval){
  const p={hz:60,pf:.6,leak:1,response:12,light:1,vdd:4.99325,ron:450,frames:12,...options}
  const n=w*h
  if(!(words instanceof Uint16Array)||words.length!==n||!panelApi.prepare(w,h))
    throw Error('面板尺寸无效')
  const view=(i,Type,length)=>new Type(panelApi.memory.buffer,panelApi.address(i),length)
  const lamp=p.backlight??{}
  const mode=clock?2:previous?1:0
  if(!clock && !Number.isInteger(p.frames))throw Error('面板帧数无效')
  view(0,Float64Array,22).set([p.hz,p.pf,p.leak,p.response,p.light,p.vdd,p.ron,
    clock?p.vdd:p.lampV??p.vdd,lamp.current_a??.015,lamp.vf??2.7,lamp.slope_ohm??12,lamp.knee??.2,
    previous?.frames??0,clock?.line??0,clock?.phase??0,interval??p.frames,previous?.hold??0])
  view(1,Uint16Array,n).set(words)
  if(previous){
    if(previous.w!==w||previous.h!==h)throw Error('面板状态尺寸不一致')
    view(2,Float32Array,n*3).set(previous.voltage)
    view(3,Float32Array,n*3).set(previous.transmission)
    view(4,Float64Array,h).set(previous.rowPC)
  }
  if(clock)view(5,Float64Array,3*w).set(clock.drive)
  if(!panelApi.advance(mode))throw Error('面板参数或扫描时钟无效')
  const a=view(0,Float64Array,22)
  const result=clock?previous:{w,h}
  Object.assign(result,{hz:p.hz,vdd:p.vdd,frames:a[12],hold:a[16],ledA:a[17],ledV:a[18],
    light:a[19],meanUA:a[20],voltage:view(2,Float32Array,n*3).slice(),transmission:view(3,Float32Array,n*3).slice(),
    rowPC:view(4,Float64Array,h).slice(),rgb:view(6,Uint8ClampedArray,n*4).slice()})
  if(clock){
    result.scanLine=clock.line=a[13]
    clock.phase=a[14]
    clock.drive.set(view(5,Float64Array,3*w))
  }
  return result
}

class PanelCircuit {
  constructor(w=320,h=240){this.w=w;this.h=h}
  render(words,settings,previous){return exchange(this.w,this.h,words,settings,previous)}
}
class RowClock {
  constructor(frame){
    this.frame=frame;this.phase=0;this.line=0
    this.drive=new Float64Array(frame.w*3)
  }
  advance(words,seconds,p){
    return exchange(this.frame.w,this.frame.h,words,p,this.frame,this,seconds)
  }
}
module.exports={PanelCircuit,RowClock}
