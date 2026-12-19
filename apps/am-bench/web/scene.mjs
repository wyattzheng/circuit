import {readFileSync} from 'node:fs'

// Translate the reference scene's static literals once during migration.
// The electrical worker and the scene share these layout inputs.
export function sceneSource(read,attributes){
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
  const display=readFileSync(new URL('../../../packages/view/web/surface.js',import.meta.url),'utf8')
  const view=read('space/view.js')
    .replace(/function showPanel\(frame\)\{[^}]*\}/,
      "const showPanel=bindSurface(fixture.scope,screen,screenObj,$('scopePlot'),draw);")
    .replace(/function showSupply\(frame\)\{[^}]*\}/,
      "const showSupply=bindSurface(fixture.supply,lcd,display,$('powerPixels'),draw);")
  if(!body.includes('fixture.board.holes')||!body.includes('fixture.rod.length')||
    !view.includes('bindSurface(fixture.supply')||!view.includes('bindSurface(fixture.scope'))
    throw Error('工作台属性缺失')
  return {model,view:[model,body,read('space/model.js'),display,view].join('\n')}
}
