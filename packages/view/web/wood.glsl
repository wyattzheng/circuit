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
