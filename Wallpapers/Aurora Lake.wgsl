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
let y=abs(u.y-.64);
let x=p.x+select(.012*sin(y*310.+t*2.)*sin(35.*y+t),0.,u.y<.64);
let band=y-.19-.08*sin(5.*x+t*.3)-.04*sin(10.*x-t*.45);
let ray=.72+.15*sin(102.*x+4.*sin(x*21.+t))+.1*sin(245.*x+t);
let sky=mix(vec3f(.03,.17,.18),vec3f(.005,.01,.07),smoothstep(0.,.5,y));
let light=mix(vec3f(.04,.93,.53),vec3f(.48,.18,.97),.5+.5*sin(x*4.+t*.23));
c=sky+light*ray*exp(-abs(band)*select(7.,36.,band<0.))+stars;
let ridge=.06+.027*sin(16.*x)+.018*sin(29.*x)+.005*sin(93.*x);
c=mix(vec3f(.01,.025,.05),c,smoothstep(ridge,ridge+.003,y));
if(u.y>.64){c*=.42+.15*sin(y*380.+t*2.);}
return vec4f(c,1.);}
