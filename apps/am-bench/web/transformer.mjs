// The existing receiver still consumes a Circuit. Rust supplies its complete
// pin order, primitive types, connections, component values and loss budget.
import {Circuit} from './circuit.mjs'
import {Capacitor,Inductor,MutualInductance,ParasiticCapacitor} from './elements.mjs'
import api from 'circuit:wasm'
const constructors={Capacitor,Inductor,MutualInductance,ParasiticCapacitor}
const decoder=new TextDecoder()
function read(pointer){
  if(!pointer)throw RangeError('中周参数无效')
  return JSON.parse(decoder.decode(new Uint8Array(api.memory.buffer,pointer,api.if_bytes())))
}
export const IF_HZ=api.if_hz()
export function canSpec(stage,count,quality=76){
  if(![stage,count].every(n=>Number.isInteger(n)&&n>0&&n<=3))throw RangeError('中周级次无效')
  return read(api.if_stage(stage,count,quality))
}
export class IFTransformer extends Circuit {
  constructor(spec){
    const {turns,q,henry,farad,k,primaryK,stray,secondaryC}=spec
    if(turns.length!==3||!turns.every(n=>Number.isInteger(n)&&n>0&&n<=0xffffffff))throw RangeError('匝数无效')
    const {ports,parts}=read(api.if_circuit(...turns,q,henry,farad,k,primaryK,stray,secondaryC))
    super('IFTransformer',ports,[],spec)
    for(const [id,pins,type,...params] of parts)this.add(id,new constructors[type](...params),...pins)
  }
}
