struct PostUniform {
    // x=exposure, y=bloom_intensity, z=bloom_enabled, w=tonemap_mode (0=none,1=reinhard,2=aces)
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> post: PostUniform;
@group(0) @binding(1) var scene_tex: texture_2d<f32>;
@group(0) @binding(2) var bloom_tex: texture_2d<f32>;
@group(0) @binding(3) var linear_sampler: sampler;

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

fn tonemap_reinhard(c: vec3<f32>) -> vec3<f32> {
    return c / (c + vec3<f32>(1.0));
}

// ACES approximation (Narkowicz 2015)
fn tonemap_aces(c: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let cc = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((c * (a * c + b)) / (c * (cc * c + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let exposure = max(post.params.x, 0.0);
    let bloom_intensity = post.params.y;
    let bloom_enabled = post.params.z > 0.5;
    let mode = i32(post.params.w + 0.5);

    var color = textureSampleLevel(scene_tex, linear_sampler, in.uv, 0.0).rgb * exposure;
    if (bloom_enabled) {
        let bloom = textureSampleLevel(bloom_tex, linear_sampler, in.uv, 0.0).rgb;
        color += bloom * bloom_intensity;
    }

    var mapped: vec3<f32>;
    if (mode == 1) {
        mapped = tonemap_reinhard(color);
    } else if (mode == 2) {
        mapped = tonemap_aces(color);
    } else {
        mapped = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
    }

    return vec4<f32>(mapped, 1.0);
}
