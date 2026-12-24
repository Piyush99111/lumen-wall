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
let y=.61-u.y;
let x=p.x+select(.012*sin(430.*y+t*2.)+.02*sin(223.*y-t),0.,y>0.);
let d=length(vec2f(x,abs(y)-.14));
c=mix(vec3f(1.,.28,.16),vec3f(.06,.015,.16),smoothstep(.0,.58,abs(y)));
c+=vec3f(1.,.34,.09)*exp(-5.*d);
let sun=1.-smoothstep(.145,.148,d);
c=mix(c,vec3f(1.,.86,.42),sun*smoothstep(-.9,-.8,sin(abs(y)*200.+t)+abs(y)*6.));
if(y<0.){c*=.37+.14*sin(y*250.+t);c+=vec3f(.8,.31,.13)*exp(-abs(x)*13.)*pow(.5+.5*sin(340.*y+t),5.);}
c*=smoothstep(0.,.012,abs(y));
return vec4f(c,1.);}
