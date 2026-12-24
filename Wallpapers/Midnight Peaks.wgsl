// clock.x is elapsed seconds, clock.yz is the scaled framebuffer size.
@group(0) @binding(0) var<uniform> clock: vec4f;

@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = array(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
    return vec4f(p[i], 0., 1.);
}

fn hash(v:vec2f)->f32{return fract(sin(dot(v,vec2f(41.71,91.32)))*43758.54);}
@fragment fn fs_main(@builtin(position) pixel:vec4f)->@location(0) vec4f{
let u=pixel.xy/clock.yz;
let p=(pixel.xy-.5*clock.yz)/clock.z;
let t=clock.x;
let s=p*110.;
let z=hash(floor(s));
let stars=step(.986,z)*(.55+.28*sin(t+z*800.))*(1.-smoothstep(.015,.136,length(fract(s)-.5)));
var c=vec3f(.005,.012,.027);
c=mix(vec3f(.025,.03,.14),vec3f(.74,.34,.57),smoothstep(.0,.8,u.y))+stars;
let d=length(p-vec2f(.29,-.17));
c+=vec3f(.95,.76,.52)*(.85*(1.-smoothstep(.092,.094,d))+.3*exp(-d*8.));
for(var i=0;i<5;i++){
let k=f32(i);
let x=p.x+t*.005*(k+1.)+k*7.;
let h=.52+.1*k+.083*sin(6.*x)+.046*sin(12.*x)+.012*sin(39.*x)+.007*sin(75.*x);
c=mix(c,mix(vec3f(.33,.22,.47),vec3f(.012,.022,.072),k*.25),smoothstep(h,h+.003,u.y));
}
return vec4f(c,1.);}
