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
let grid=p*vec2f(73.,47.);
let col=floor(grid.x);
let seed=hash(vec2f(col,7.));
let trail=fract(grid.y/38.-t*(.09+.19*seed)+seed*9.);
let bit=hash(floor(grid)*19.+floor(fract(grid)*vec2f(5.,7.))+floor(t*2.+seed));
let ink=step(.52,bit)*step(fract(grid.x),.78)*step(fract(grid.y),.84);
c+=mix(vec3f(.65,1.,.88),vec3f(.03,.91,.45),smoothstep(0.,.07,trail))*ink*exp(-trail*5.);
return vec4f(c,1.);}
