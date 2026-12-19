// WebGL adapter for circuit-view's interleaved meshes. Camera movement reuses the light pass.
function renderer(canvas) {
  const gl=canvas.getContext('webgl2',{antialias:true,alpha:false})
  if(!gl) throw Error('此浏览器无法启动 WebGL 2')
  const vertex=`#version 300 es
    layout(location=0) in vec3 position;
    layout(location=1) in vec3 normal;
    layout(location=2) in vec4 material;
    uniform mat4 camera;
    out vec3 p, n;
    out vec4 base;
    void main(){
      p=position; n=normal; base=material;
      gl_Position=camera*vec4(p,1.);
    }`
  const fragment=`#version 300 es
    precision highp float;
    in vec3 p,n;
    in vec4 base;
    uniform mat4 light, camera;
    uniform highp sampler2DShadow depth;
    out vec4 pixel;

    float hash(vec2 p){
      vec3 q=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973));
      q+=dot(q,q.yzx+33.33);
      return fract((q.x+q.y)*q.z);
    }
    float noise(vec2 p) {
      vec2 f=fract(p); f=f*f*(3.-2.*f);
      vec2 i=floor(p);
      return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);
    }
    vec3 wood(vec2 p) {
      float warp=noise(p*vec2(.015,.069))*2.7+noise(p*.012)*3.;
      vec2 q=vec2(p.x*.12,(p.y+warp));
      float grain=noise(q*vec2(.38,.5))*.35+noise(q*vec2(.5,3.1))*.26+noise(q*vec2(.26,11.))*.16;
      grain+=noise(p*.035)*.17+noise(p*9.)*.06;
      return mix(vec3(.695,.51,.347),vec3(.976,.856,.704),grain);
    }
    float shadow(vec3 N){
      vec3 q=(light*vec4(p+N*.085,1.)).xyz*.5+.5;
      if(any(greaterThan(abs(q.xy-.5),vec2(.494)))) return 1.;
      float v=0.;
      float radius=base.a==1. ? .006 : .0014;
      for(int i=0;i<16;i++){
        float a=float(i)*2.39996;
        vec2 d=vec2(cos(a),sin(a))*sqrt(float(i)/16.)*radius;
        v+=texture(depth,q+vec3(d,-.0006-radius*.34));
      }
      return v/16.;
    }
    void main(){
      vec3 N=normalize(n);
      vec3 L=normalize(vec3(-.56,1.,-.44));
      vec3 V=-normalize(vec3(camera[0][2],camera[1][2],camera[2][2]));
      float lit=shadow(N);
      float shade=.57+.125*N.y+.31*max(0.,dot(L,N))*lit;
      vec3 col=base.rgb;
      if(base.a==1.) {
        col=wood(p.xz);
        vec2 gap=max(abs(p.xz-vec2(18,0))-vec2(42.,26.6),0.);
        vec2 gap2=max(abs(p.xz-vec2(-53,0))-vec2(17.4,23.),0.);
        shade*=1.-.32*exp(-min(length(gap),length(gap2))*.55);
        shade*=1.-.09*smoothstep(55.,144.,length(p.xz));
      }
      float gloss=base.a==2.? .35 : (base.a==1.? .018:.092);
      float spec=pow(max(dot(normalize(V+L),N),0.),24.)*gloss*lit;
      vec3 result=base.a==3.?col:col*shade+spec;
      pixel=vec4(result,1.);
    }`
  function program(fs){
    const p=gl.createProgram()
    for(const [type,src] of [[gl.VERTEX_SHADER,vertex],[gl.FRAGMENT_SHADER,fs]]){
      const shader=gl.createShader(type)
      gl.shaderSource(shader,src)
      gl.compileShader(shader)
      if(!gl.getShaderParameter(shader,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(shader))
      gl.attachShader(p,shader)
    }
    gl.linkProgram(p)
    if(!gl.getProgramParameter(p,gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p))
    return p
  }
  const color=program(fragment), shadow=program('#version 300 es\nvoid main(){}')
  const size=2048, texture=gl.createTexture(), target=gl.createFramebuffer()
  const T=gl.TEXTURE_2D, F=gl.FRAMEBUFFER
  gl.bindTexture(T,texture)
  gl.texStorage2D(T,1,gl.DEPTH_COMPONENT24,size,size)
  gl.texParameteri(T,gl.TEXTURE_COMPARE_MODE,gl.COMPARE_REF_TO_TEXTURE)
  for(const key of [gl.TEXTURE_MAG_FILTER,gl.TEXTURE_MIN_FILTER])gl.texParameteri(T,key,gl.LINEAR)
  gl.bindFramebuffer(F,target)
  gl.framebufferTexture2D(F,gl.DEPTH_ATTACHMENT,T,texture,0)
  gl.drawBuffers([gl.NONE])
  gl.readBuffer(gl.NONE)
  if(gl.checkFramebufferStatus(F)!==gl.FRAMEBUFFER_COMPLETE)throw Error('无法创建深度纹理')
  gl.enable(gl.DEPTH_TEST)
  const objects=[0,1].map(()=>{
    const buffer=gl.createBuffer(), vao=gl.createVertexArray()
    gl.bindVertexArray(vao)
    gl.bindBuffer(gl.ARRAY_BUFFER,buffer)
    for(let i=0;i<3;i++){
      gl.enableVertexAttribArray(i)
      gl.vertexAttribPointer(i,i===2?4:3,gl.FLOAT,false,40,i*12)
    }
    return {buffer,vao,count:0}
  })
  const light=new Float32Array([1/94,0,0,0, .56/94,.44/94,-1/75,0, 0,1/94,0,0, 0,0,0,1])
  function draw(prog,matrix,w,h) {
    gl.viewport(0,0,w,h)
    gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT)
    gl.useProgram(prog)
    gl.uniformMatrix4fv(gl.getUniformLocation(prog,'camera'),false,matrix)
    if(prog===color)gl.uniformMatrix4fv(gl.getUniformLocation(prog,'light'),false,light)
    for(const {count,vao} of objects){
      gl.bindVertexArray(vao)
      gl.drawArrays(gl.TRIANGLES,0,count)
    }
  }
  return {
    upload(fixed,moving){
      for(const [i,data] of [fixed,moving].entries()){
        if(!data)continue
        gl.bindBuffer(gl.ARRAY_BUFFER,objects[i].buffer)
        gl.bufferData(gl.ARRAY_BUFFER,data,gl.STATIC_DRAW)
        objects[i].count=data.length/10
      }
      gl.bindFramebuffer(F,target)
      gl.bindTexture(T,null)
      draw(shadow,light,size,size)
      gl.bindFramebuffer(F,null)
      gl.bindTexture(T,texture)
    },
    render(matrix){draw(color,matrix,canvas.width,canvas.height)}
  }
}
