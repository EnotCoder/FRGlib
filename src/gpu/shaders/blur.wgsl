struct BlurParams {
    // xy = direction * texel_size, zw = unused
    direction: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: BlurParams;
@group(0) @binding(1) var src_tex: texture_2d<f32>;
@group(0) @binding(2) var linear_sampler: sampler;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let p = positions[index];
    var out: VsOut;
    out.position = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 1.0 - (p.y * 0.5 + 0.5));
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let dir = params.direction.xy;
    // 9-tap gaussian
    let weights = array<f32, 5>(0.227027, 0.1945946, 0.1216216, 0.054054, 0.016216);
    var result = textureSampleLevel(src_tex, linear_sampler, in.uv, 0.0).rgb * weights[0];
    for (var i: i32 = 1; i < 5; i = i + 1) {
        let off = dir * f32(i);
        result += textureSampleLevel(src_tex, linear_sampler, in.uv + off, 0.0).rgb * weights[i];
        result += textureSampleLevel(src_tex, linear_sampler, in.uv - off, 0.0).rgb * weights[i];
    }
    return vec4<f32>(result, 1.0);
}
