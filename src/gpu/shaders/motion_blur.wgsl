// Fullscreen camera motion blur post-process.
//
// Reconstructs world position from the depth buffer, projects it with the
// previous frame's view-projection, and blurs the scene color along the
// resulting screen-space velocity. This captures camera motion; moving objects
// on a static camera are not blurred (no per-object velocity buffer).

struct BlurUniform {
    inv_view_proj: mat4x4<f32>,
    prev_view_proj: mat4x4<f32>,
    // x = strength, y = sample count, z = max velocity in UV units, w = unused
    params: vec4<f32>,
    // x = width, y = height, z = 1/width, w = 1/height
    screen: vec4<f32>,
};

@group(0) @binding(0) var<uniform> blur: BlurUniform;
@group(0) @binding(1) var color_tex: texture_2d<f32>;
@group(0) @binding(2) var color_sampler: sampler;
@group(0) @binding(3) var depth_tex: texture_2d<f32>;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VsOut {
    // One oversized triangle covers the whole screen.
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

fn load_depth(uv: vec2<f32>) -> f32 {
    let dims = vec2<i32>(i32(blur.screen.x), i32(blur.screen.y));
    let coord = clamp(vec2<i32>(uv * blur.screen.xy), vec2<i32>(0, 0), dims - vec2<i32>(1, 1));
    return textureLoad(depth_tex, coord, 0).x;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let color = textureSampleLevel(color_tex, color_sampler, uv, 0.0);

    let depth = load_depth(uv);

    // Reconstruct current clip-space position (wgpu NDC: z in [0, 1]).
    let ndc = vec4<f32>(
        uv.x * 2.0 - 1.0,
        (1.0 - uv.y) * 2.0 - 1.0,
        depth,
        1.0,
    );

    let world = blur.inv_view_proj * ndc;
    if (abs(world.w) < 0.000001) {
        return color;
    }
    let world_pos = world.xyz / world.w;

    let prev_clip = blur.prev_view_proj * vec4<f32>(world_pos, 1.0);
    if (abs(prev_clip.w) < 0.000001) {
        return color;
    }
    let prev_ndc = prev_clip.xy / prev_clip.w;
    let prev_uv = vec2<f32>(
        prev_ndc.x * 0.5 + 0.5,
        1.0 - (prev_ndc.y * 0.5 + 0.5),
    );

    var velocity = (uv - prev_uv) * blur.params.x;

    // Clamp velocity to avoid extreme smearing on disocclusions/teleports.
    let max_vel = blur.params.z;
    let vel_len = length(velocity);
    if (vel_len > max_vel && vel_len > 0.000001) {
        velocity = velocity / vel_len * max_vel;
    }

    let samples = max(u32(blur.params.y), 1u);
    if (samples <= 1u || vel_len < 0.0001) {
        return color;
    }

    var accum = vec3<f32>(0.0);
    let f_samples = f32(samples);
    for (var i: u32 = 0u; i < samples; i = i + 1u) {
        let t = (f32(i) / (f_samples - 1.0)) - 0.5;
        let sample_uv = clamp(uv + velocity * t, vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0));
        accum += textureSampleLevel(color_tex, color_sampler, sample_uv, 0.0).rgb;
    }

    let blurred = accum / f_samples;
    return vec4<f32>(blurred, color.a);
}
