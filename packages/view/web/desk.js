// Light oak. World-space grain follows the table through every camera move.
import * as T from 'three'
import woodShader from './wood.glsl'
export function lightOak({ floor, world, sun, fill, renderer }) {
  const oak = new T.MeshStandardMaterial({ roughness: 0.82, metalness: 0 })
  oak.onBeforeCompile = (shader) => {
    shader.vertexShader =
      'varying vec2 timberPoint;\n' +
      shader.vertexShader.replace(
        '#include <begin_vertex>',
        '#include <begin_vertex>\ntimberPoint=(modelMatrix*vec4(position,1.)).xz;',
      )
    shader.fragmentShader =
      'varying vec2 timberPoint;\n' +
      woodShader +
      shader.fragmentShader.replace(
        '#include <color_fragment>',
        `#include <color_fragment>
    vec3 grainColor=wood(timberPoint*.33);
    float falloff=1.-.13*smoothstep(150.,460.,length(timberPoint));
    diffuseColor.rgb=pow(grainColor,vec3(2.2))*falloff;`,
      )
  }
  floor.material = oak
  world.background = new T.Color(0xdbc09f)
  sun.position.set(-175, 385, -130)
  sun.color.set(0xfff3df)
  sun.intensity = 1.95
  fill.intensity = 0.68
  renderer.shadowMap.autoUpdate = false
  renderer.shadowMap.needsUpdate = true
  renderer.shadowMap.type = T.PCFShadowMap
  sun.shadow.radius = 3.4
  sun.shadow.bias = -0.00012
}
