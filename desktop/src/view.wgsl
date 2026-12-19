// Sprites in the active viewport. Each instance is a projected emission site.
struct Output {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
}
@vertex
fn vs_main(@builtin(vertex_index) index: u32,
           @location(0) rect: vec4f,
           @location(1) color: vec4f) -> Output {
    let corners = array<vec2f,6>(vec2f(-1.,-1.),vec2f(1.,-1.),vec2f(1.,1.),
                                  vec2f(-1.,-1.),vec2f(1.,1.),vec2f(-1.,1.));
    let uv = corners[index];
    return Output(vec4f(rect.xy + uv * rect.zw,0.,1.),uv,color);
}
@fragment
fn fs_main(in: Output) -> @location(0) vec4f {
    let r = max(abs(in.uv.x),abs(in.uv.y));
    let core = 1.0 - smoothstep(0.24,0.36,r);
    let halo = 0.33 * pow(max(0.,1.0-length(in.uv)),2.0);
    let light = mix(in.color.rgb,vec3f(1.0),0.13 * core);
    return vec4f(light, min(1.0,core+halo)*in.color.a);
}
