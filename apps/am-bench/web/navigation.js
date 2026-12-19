// Camera and hit-test adapter. The Rust framing code only consumes placement attributes.
const lens=new WebAssembly.Instance(new WebAssembly.Module(
  Uint8Array.from(atob('__VIEW_WASM__'),c=>c.charCodeAt(0))
)).exports
let view=0,scheduled=false,geo=null,poseTicket=0
const stage=$('stage'),dock=$('dock')
const partNames={L:'磁棒初级',cv:'调谐电容',supply:'DP100',b1:'Q1',b2:'Q2',bx:'QX',kps:'次级耦合',cf:'反馈电容',turns:'反馈线圈',IFQ:'中周',ifGain:'混频',bypass:'去耦',D1:'2AP10'}
for(const [group,key] of [[capG,'cv'],[antenna,'L'],[ps,'supply'],[cells,'supply'],[scope,'scope'],[probeG,'probe'],[board,'board']])own(group,key)
function draw(){
 if(scheduled)return
 scheduled=true
 requestAnimationFrame(()=>{scheduled=false;renderer.render(world,camera)})
}

function look(index,animate=true){
 const w=container.clientWidth,h=container.clientHeight
 if(!w||!h)return
 const bottom=Math.min(h*.26,h-dock.getBoundingClientRect().top+8)
 const aspect=w/(h-bottom)
 const half=Math.tan(13*pi/180)
 const target=V(),eye=V()
 if(index===0){
   const ptr=lens.overview(aspect,ps.position.x||-126)
   const pose=new Float64Array(lens.memory.buffer,ptr,6)
   eye.fromArray(pose);target.fromArray(pose,3)
 }else{
   const [center,axis,width,height]=[
     null,[[0,13,1],[.03,1,.62],192,112],
     [[0,10,0],[0,1,.001],185,90],
     [[1,12,-68],[.18,.75,1],226,93],
     [[56,16,7],[.14,.8,1],76,64],
     [[155,38,-38],[0,1,.025],94,77],
     [[-125,28,-17],[-.48,.75,1],99,91],
     [ps.position.clone().add(V(0,12,0)),[.08,1,.45],145,85]
   ][index]
   target.copy(vec(center))
   eye.copy(target).addScaledVector(vec(axis).normalize(),Math.max(width/aspect,height)/(2*half)*1.055)
 }
 view=index
 const ticket=++poseTicket
 const from=camera.position.clone(),at=controls.target.clone()
 camera.fov=360/pi*Math.atan(half*h/(h-bottom))
 camera.setViewOffset(w,h,0,bottom/2,w,h)
 const start=performance.now()
 const duration=animate&&!matchMedia('(prefers-reduced-motion: reduce)').matches?350:0
 function fit(now){
   if(ticket!==poseTicket)return
   const t=duration?Math.min(1,(now-start)/duration):1
   const progress=t*t*(3-2*t)
   controls.target.lerpVectors(at,target,progress)
   camera.position.lerpVectors(from,eye,progress)
   controls.update()
   draw()
   if(t<1)requestAnimationFrame(fit)
 }
 fit(start)
}
function resize(){
 renderer.setPixelRatio(Math.min(2,devicePixelRatio))
 renderer.setSize(container.clientWidth,container.clientHeight,false)
 look(view,false)
}
new ResizeObserver(resize).observe(container)
controls.addEventListener('change',draw)
controls.addEventListener('start',()=>{poseTicket++})
controls.enablePan=true
controls.maxDistance=2000
controls.minDistance=38
controls.maxPolarAngle=1.30
controls.rotateSpeed=.72
controls.screenSpacePanning=true
;[...$('views').children].forEach((el,j)=>el.onclick=()=>look(j,false))

const ray=new T.Raycaster(),pointer=new T.Vector2()
function hit(e){
 const r=stage.getBoundingClientRect()
 pointer.set(2*(e.clientX-r.left)/r.width-1,1-2*(e.clientY-r.top)/r.height)
 ray.setFromCamera(pointer,camera)
 for(const {object} of ray.intersectObjects([components,capG,returnPath,antenna,ps,cells,scope,probeG,leads,psWire,board],true)){
   let key='',visible=true
   for(let o=object;o;o=o.parent){if(!o.visible)visible=false;key=key||o.userData.key}
   if(visible&&key)return key
 }
}
function equip(key){
 if(!key){look(0);return}
 if(key==='cv'){if(view!==6)look(6);$('cvTuner').hidden=false;return}
 if(key.startsWith('@')){$('tap').value=key.slice(1);$('tap').onchange();return}
 if(key==='plugDepth'){$('plugDepth').value=+$('plugDepth').value>0?-6:4;$('plugDepth').oninput();return}
 const focus={scope:5,board:1,D1:4,supply:7,L:3,cv:6,probe:4}[key]
 if(focus&&view!==focus){look(focus);return}
 if(key==='scope'||key==='board'||key==='probe'||key==='D1'){look(0);return}
 if(key==='jumpHeight'){look(4);return}
 if($(key)&&window.editPart)window.editPart(key,partNames[key]||key)
}

const pressed=new Set()
let down,plug
stage.addEventListener('pointerdown',e=>{
 pressed.add(e.pointerId)
 if(pressed.size>1||e.button!==0){down=null;plug=null;return}
 const key=hit(e)
 down={x:e.clientX,y:e.clientY,id:e.pointerId,key}
 if(key!=='plugDepth')return
 e.stopImmediatePropagation()
 stage.setPointerCapture(e.pointerId)
 plug={...down,depth:+$('plugDepth').value}
},true)
stage.addEventListener('pointermove',e=>{
 if(plug&&e.pointerId===plug.id){
   e.stopImmediatePropagation()
   const dy=e.clientY-plug.y
   if(Math.abs(dy)<4&&!plug.moved)return
   plug.moved=true
   const depth=Math.max(-6,Math.min(4,plug.depth+Math.round(dy/6)))
   if(depth!==+$('plugDepth').value){$('plugDepth').value=depth;$('plugDepth').oninput()}
 }else if(!e.buttons&&e.pointerType==='mouse'){
   stage.style.cursor=hit(e)?'pointer':'grab'
 }
},true)
for(const type of ['pointercancel','pointerup'])stage.addEventListener(type,e=>{
 pressed.delete(e.pointerId)
 if(!down||down.id!==e.pointerId)return
 if(plug)e.stopImmediatePropagation()
 if(type==='pointerup'&&!plug?.moved&&Math.hypot(e.clientX-down.x,e.clientY-down.y)<5) equip(down.key)
 down=null;plug=null
},true)
resize()
