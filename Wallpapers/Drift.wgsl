// clock.x is elapsed seconds, clock.yz is the scaled framebuffer size.
@group(0) @binding(0) var<uniform> clock: vec4f;

@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = array(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
    return vec4f(p[i], 0., 1.);
}

@fragment fn fs_main(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let uv = pixel.xy / clock.yz;
    let t = clock.x * 0.16;
    let wave = 0.52 + 0.14 * sin(uv.x * 4.8 + t) + 0.08 * sin(uv.x * 7.2 - t);
    let haze = 1.0 - smoothstep(0.0, 0.56, abs(uv.y - wave));
    let light = mix(vec3f(0.02, 0.30, 0.28), vec3f(0.22, 0.08, 0.38), uv.x);
    return vec4f(vec3f(0.005, 0.012, 0.035) + light * haze * haze, 1.0);
}
