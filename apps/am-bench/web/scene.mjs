import {readFileSync} from 'node:fs'

// Translate the reference scene's static literals once during migration.
// The electrical worker and the scene share these layout inputs.
export function sceneSource(read,attributes,wasm){
  const bind=src=>src
    .replace('const pitch=2.54,X=i=>(i-32)*pitch,top=9;', 'const pitch=fixture.board.pitch,X=i=>(i-(fixture.board.columns+1)/2)*pitch,top=fixture.board.top;')
    .replace('[-12.6,63,.4,copper','[-12.6,fixture.rod.primary,.4,copper')
    .replace('[22,14,.4,0x24b383','[22,fixture.rod.secondary,.4,0x24b383')
  const model='const fixture='+JSON.stringify(attributes)+';\n'+bind(read('src/layout.js'))
  const body=bind(read('space/core.js'))
    .replace('[166,8.6,55]','[fixture.board.width,8.6,fixture.board.depth]')
    .replace('for(let r of prefix)hole(X(i),rowZ[r]*pitch);','')
    .replace('if(i>=3&&i<=61&&(i-3)%6!==5)for(let z of rails)hole(X(i),z*pitch)','')
    .replace('for(let i=1;i<=63;i++){','for(const pt of fixture.board.holes)hole(...pt);\nfor(let i=1;i<=fixture.board.columns;i++){')
    .replace('],5,200,0x3b414c','],fixture.rod.diameter/2,fixture.rod.length,0x3b414c')
    .replace('tex(320,240)','tex(fixture.scope.width,fixture.scope.height)')
    .replace('tex(160,80)','tex(fixture.supply.width,fixture.supply.height)')
    .replace(/const timber=tex[\s\S]*?oak\.roughness=\.84;/,()=>desktop)
  const display=shared('surface.js')
  const navigation=local('navigation.js').replace('__VIEW_WASM__',wasm.toString('base64'))
  const view=read('space/view.js').slice(read('space/view.js').indexOf('function positionDial'))
    .replace(/function showSupply\(frame\)\{[^}]*\}/,
      "const showSupply=bindSurface(fixture.supply,lcd,display,$('powerPixels'),draw);")
    .replace('draw();return geo','renderer.shadowMap.needsUpdate=true;if(!initialized){look(0,false);initialized=true}draw();return geo')
  if(!body.includes('fixture.board.holes')||!body.includes('fixture.rod.length')||
    !body.includes('woodShader')||!view.includes('bindSurface(fixture.supply'))
    throw Error('工作台属性缺失')
  return {model,view:[model,body,read('space/model.js'),display,navigation,
    "let initialized=false;const showPanel=bindSurface(fixture.scope,screen,screenObj,$('scopePlot'),draw);",view].join('\n')}
}

const local=file=>readFileSync(new URL(file,import.meta.url),'utf8')
const shared=file=>local('../../../packages/view/web/'+file)
const desktop='const woodShader='+JSON.stringify(shared('wood.glsl'))+';\n'+shared('desk.js')
