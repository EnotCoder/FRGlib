struct Params {
    // x=threshold, y=soft_knee, zw=unused
    values: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var scene_tex: texture_2d<f32>;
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
    let color = textureSampleLevel(scene_tex, linear_sampler, in.uv, 0.0).rgb;
    let brightness = max(color.r, max(color.g, color.b));
    let threshold = params.values.x;
    let knee = max(params.values.y, 0.0001);
    let soft = clamp((brightness - threshold + knee) / (2.0 * knee), 0.0, 1.0);
    let contrib = max(brightness - threshold, 0.0) / max(brightness, 0.0001);
    let factor = max(contrib, soft * soft);
    return vec4<f32>(color * factor, 1.0);
}
