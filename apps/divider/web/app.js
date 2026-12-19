// The worker owns the only circuit session. The UI instance uses only the camera exports.
function workerMain(){
  let wasm, initialized=false
  function copy(index,Type){
    return new Type(wasm.memory.buffer,wasm.address(index),wasm.length(index)).slice()
  }
  onmessage=({data})=>{
    try {
      if(data.module) wasm=new WebAssembly.Instance(data.module).exports
      const {rev,input}=data
      if(!wasm.update(rev,input.depth,input.r1,input.r2,input.cap))throw Error('求解失败，保留上次结果')
      const result=copy(2,Float64Array),moving=copy(1,Float32Array)
      const fixed=initialized?null:copy(0,Float32Array)
      initialized=true
      postMessage({rev,input,result,fixed,moving},[result.buffer,moving.buffer,...(fixed?[fixed.buffer]:[])])
    }catch(e){postMessage({rev:data.rev,error:e.message})}
  }
}

const $=selector=>document.querySelector(selector)
const notice=$('#message')
function fail(error){notice.textContent=error.message||error;notice.hidden=false}
function plot(trace,time){
  const canvas=$('#plot'), c=canvas.getContext('2d')
  $('#range').textContent='0–6 V  /  '+(time*1000).toFixed(0)+' ms'
  c.setTransform(3,0,0,3,0,0)
  c.clearRect(0,0,208,62)
  c.lineWidth=0.65
  c.strokeStyle='#ffffff24'
  for(let i=0;i<5;i++)for(let j=0;j<4;j++)c.strokeRect(2+i*40.8,3+j*14,40.8,14)
  c.lineJoin='round'
  c.beginPath()
  trace.forEach((v,i)=>c.lineTo(2+204*i/(trace.length-1),59-56*v/6))
  c.strokeStyle='#9feec6'
  c.lineWidth=1.9
  c.stroke()
}

async function start(){
  const bench=$('#bench'),render=renderer(bench)
  const module=await WebAssembly.compile(Uint8Array.from(atob(binary),c=>c.charCodeAt(0)))
  const camera=new WebAssembly.Instance(module).exports
  const url=URL.createObjectURL(new Blob(['('+workerMain.toString()+')()'],{type:'text/javascript'}))
  const worker=new Worker(url)
  URL.revokeObjectURL(url)
  worker.onerror=e=>fail(e.message||'无法启动求解器')
  const tags=[...document.querySelectorAll('.tag')]
  const initial={depth:4,r1:1000,r2:1000,cap:1e-6}
  const view={yaw:.22,pitch:.95,zoom:1}
  const popup=$('aside'), value=$('#value')
  const ohm=n=>n>=1000?(n/1000)+' kΩ':n+' Ω'
  const micro=n=>Number((n*1e6).toFixed(2))+' µF'
  const clamp=(x,a,b)=>Math.min(b,Math.max(a,x))
  let selected,revision=0,desired=initial,accepted,frame,staticMesh,points=[],drag,pending=false
  function submit(change){
    desired={...desired,...change}
    worker.postMessage({rev:++revision,input:desired,module:revision===1?module:null})
  }
  function renderFrame(){
    pending=false
    if(!frame)return
    const w=innerWidth,h=innerHeight,ratio=Math.min(2,devicePixelRatio)
    if(bench.width!==Math.round(w*ratio)||bench.height!==Math.round(h*ratio)){
      bench.width=Math.round(w*ratio);bench.height=Math.round(h*ratio)
    }
    const bytes=camera.memory.buffer
    const scale=(w<=760&&h>580)?1.05:.93
    const matrix=new Float32Array(bytes,camera.camera(view.yaw,view.pitch,w,h,view.zoom*scale),16).slice()
    const offset=h<581?12:(w<761?48:39)
    matrix[13]=2*offset/h
    render.render(matrix)
    points=tags.map((tag,i)=>{
      const ptr=camera.project(...frame.slice(5+i*3,8+i*3))
      const [x,y]=new Float32Array(bytes,ptr,2)
      return {x,y:y-offset}
    })
    const compact=w<761
    const occupied=[]
    tags.forEach((tag,i)=>{
      const {x,y}=points[i], tw=tag.offsetWidth, th=tag.offsetHeight
      const direction=i>=2?1:-1
      const left=clamp(x,tw/2+5,w-tw/2-5)
      let top=y+direction*(i===0?38:compact?32:37)
      const intersects=b=>Math.abs(b.x-left)<(tw+b.w)/2+4 && Math.abs(b.y-top)<(th+b.h)/2+4
      while(occupied.some(intersects))top+=direction*(th+6)
      occupied.push({x:left,y:top,w:tw,h:th})
      tag.style.left=left+'px'
      tag.style.top=top+'px'
      tag.style.setProperty('--lead',Math.max(0,Math.abs(y-top)-th*.5-5)+'px')
      tag.style.setProperty('--tip',(x-left)+'px')
    })
  }
  function redraw(){if(!pending){pending=true;requestAnimationFrame(renderFrame)}}
  function home(){
    popup.hidden=true
    Object.assign(view,{yaw:.22,pitch:.95,zoom:1})
    redraw()
  }
  function toggle(){submit({depth:frame[4]?-6:4})}
  function choose(i){
    selected=tags[i].id
    const cap=selected==='cap'
    $('#part').textContent=cap?'C1 · 电容':selected.toUpperCase()+' · 电阻'
    value.replaceChildren(...(cap?[1e-7,4.7e-7,1e-6,4.7e-6,1e-5]:[470,1000,2200,4700,10000]).map(v=>new Option((cap?micro:ohm)(v),String(v))))
    value.value=String(accepted[selected])
    popup.hidden=false
    popup.style.left=clamp(points[i].x-111,10,innerWidth-232)+'px'
    popup.style.top=clamp(points[i].y-126,62,innerHeight-132)+'px'
    value.focus()
  }
  value.onchange=()=>{submit({[selected]:Number(value.value)});popup.hidden=true}
  $('#dismiss').onclick=()=>popup.hidden=true
  document.onkeydown=e=>{if(e.key==='Escape')popup.hidden=true}
  $('#home').onclick=home
  $('#reset').onclick=()=>{home();submit(initial)}
  $('#toggle').onclick=toggle
  tags.forEach((tag,i)=>{
    tag.onclick=e=>{if(i)choose(i);else if(!e.detail)toggle()}
  })
  worker.onmessage=({data})=>{
    if(data.fixed)staticMesh=data.fixed
    if(data.rev!==revision)return
    if(data.error){desired=accepted||initial;fail(data.error);return}
    frame=data.result
    accepted=data.input
    render.upload(staticMesh,data.moving)
    staticMesh=null
    notice.hidden=true
    $('footer').hidden=$('#markers').hidden=false
    $('#out').value=frame[1].toFixed(3)
    $('#current').textContent='I = '+(frame[2]*1e3).toFixed(3)+' mA'
    $('#connection').textContent=frame[4]?'接通':'断开'
    $('#toggle').textContent=frame[4]?'拔出跳线':'插回跳线'
    $('#blue').textContent='↕ 50b'+([4,-6].includes(accepted.depth)?'':' · '+accepted.depth+' mm')
    $('#r1').textContent='R1  '+ohm(accepted.r1)
    $('#r2').textContent='R2  '+ohm(accepted.r2)
    $('#cap').textContent='C1  '+micro(accepted.cap)
    plot(frame.subarray(17),frame[3])
    bench.dataset.revision=String(data.rev)
    redraw()
  }
  function down(e){
    if(!frame||e.button!==0)return
    popup.hidden=true
    const {clientX:x,clientY:y}=e
    const d=points.map(p=>Math.hypot(p.x-x,p.y-y))
    const i=e.currentTarget===tags[0]?0:(Math.min(...d)<20?d.indexOf(Math.min(...d)):-1)
    drag={x,y,i,depth:desired.depth,view:{...view},moved:false}
    e.currentTarget.setPointerCapture(e.pointerId)
  }
  function move(e){
    if(!drag)return
    const dx=e.clientX-drag.x,dy=e.clientY-drag.y
    if(!drag.moved&&Math.hypot(dx,dy)<4)return
    drag.moved=true
    if(drag.i===0){
      const depth=clamp(Math.round((drag.depth+dy/8)*2)/2,-6,5)
      if(desired.depth!==depth)submit({depth})
    }else{
      view.yaw=drag.view.yaw-dx*.006
      view.pitch=clamp(drag.view.pitch+dy*.005,.23,1.54)
      redraw()
    }
  }
  function up(){
    if(drag&&!drag.moved){
      if(drag.i===0)toggle()
      if(drag.i>0)choose(drag.i)
    }
    drag=null
  }
  for(const target of [bench,tags[0]]){
    target.onpointerdown=down;target.onpointermove=move;target.onpointerup=up;target.onpointercancel=()=>drag=null
  }
  bench.onwheel=e=>{
    e.preventDefault()
    popup.hidden=true
    view.zoom=clamp(view.zoom*Math.exp(-e.deltaY*.001),.68,2.4)
    redraw()
  }
  window.onresize=()=>{popup.hidden=true;redraw()}
  submit(initial)
}
start().catch(fail)
