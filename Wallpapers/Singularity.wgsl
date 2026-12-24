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
let q=vec2f(p.x,p.y*1.13);
let r=length(q);
let a=atan2(q.y,q.x);
let disk=length(vec2f(p.x,p.y*4.));
let glow=vec3f(1.,.41,.12);
c+=stars+glow*(.35+.13*sin(a*5.+r*55.-t*2.))*exp(-4.*r);
c+=glow*exp(-abs(disk-.31)*9.)*(.64+.31*sin(disk*130.+a*4.-t*3.));
c*=smoothstep(.158,.163,r);
c+=vec3f(1.,.72,.41)*exp(-abs(r-.165)*120.);
return vec4f(c,1.);}
