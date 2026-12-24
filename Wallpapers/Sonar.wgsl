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
let r=length(p);let a=atan2(p.y,p.x);
let phase=fract((t*.6-a)/6.283185);
let grid=abs(fract(p*21.)-.5);
let ring=1.-smoothstep(.005,.022,abs(fract(r*9.+.5)-.5));
let beam=exp(-phase*7.)+exp(-phase*180.);
let f=floor(p*14.);
let dots=step(.94,hash(f))*(1.-smoothstep(.04,.085,length(fract(p*14.)-.5)));
c+=vec3f(.02,.95,.79)*(.075*step(.474,max(grid.x,grid.y))+.15*ring+.63*beam+dots*(.25+beam))*exp(-r*r*2.5);
return vec4f(c,1.);}
