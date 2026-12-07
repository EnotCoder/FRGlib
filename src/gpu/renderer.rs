use std::collections::HashMap;
use std::f32::consts::TAU;
use std::mem::size_of;
use std::num::NonZeroU64;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

use crate::gpu::camera::Camera3D;
use crate::gpu::error::Error;
use crate::gpu::gltf::{GltfModel, GpuGltfModel, GpuGltfPrimitive, MAX_JOINTS};
use crate::gpu::light::{Light, LightKind, MAX_LIGHTS};
use crate::gpu::mesh::{GpuMesh, Mesh, Vertex};
use crate::gpu::skybox::Skybox;
use crate::gpu::texture::Texture;
use crate::gpu::window::{Frame, Gpu};
use crate::gpu::GltfAnimationPlayer;
use crate::graphics::{Color, Image};

use super::color_to_linear;
use super::shaders::ShaderPreset;

/// How a draw call is lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Material {
    /// Every active light in the scene plus a little ambient and specular.
    /// The default.
    #[default]
    Lit,
    /// The colour goes to the screen unchanged. Good for grids and debug lines.
    Unlit,
    /// Unlit colour blended with alpha, without writing depth.
    ///
    /// The renderer draws these after every opaque draw and sorts them from
    /// far to near, so a glow, a billboard or a fading particle cannot hide a
    /// model behind it. Use it for anything whose colour carries transparency.
    Transparent,
    /// A custom material created with [`Renderer3D::create_material`].
    Custom(u32),
}

impl Material {
    /// Whether this material is alpha-blended and drawn after opaque geometry.
    pub fn is_transparent(self) -> bool {
        matches!(self, Material::Transparent)
    }
}

/// Camera motion blur settings (screen-space).
///
/// The blur is reconstructed from the depth buffer and camera motion between
/// frames. Moving objects on a static camera are not blurred.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionBlurSettings {
    /// Blur strength. `1.0` is a natural amount, `0.0` disables the effect.
    pub strength: f32,
    /// Number of samples along the velocity vector (more = smoother, slower).
    pub samples: u32,
    /// Maximum velocity in UV units, used to limit disocclusion artifacts.
    pub max_velocity: f32,
}

impl Default for MotionBlurSettings {
    fn default() -> Self {
        Self {
            strength: 1.0,
            samples: 8,
            max_velocity: 0.08,
        }
    }
}

impl MotionBlurSettings {
    fn sanitized(self) -> Self {
        Self {
            strength: self.strength.max(0.0),
            samples: self.samples.clamp(1, 64),
            max_velocity: self.max_velocity.max(0.0),
        }
    }
}

/// Tonemapping mode for the final post-process pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TonemapMode {
    /// No tonemapping (clamp).
    None,
    /// Reinhard tonemapping.
    #[default]
    Reinhard,
    /// ACES-like tonemapping.
    Aces,
}

impl TonemapMode {
    fn as_f32(self) -> f32 {
        match self {
            TonemapMode::None => 0.0,
            TonemapMode::Reinhard => 1.0,
            TonemapMode::Aces => 2.0,
        }
    }
}

/// Bloom settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BloomSettings {
    /// Brightness threshold for bloom extraction.
    pub threshold: f32,
    /// Bloom intensity added to the scene.
    pub intensity: f32,
    /// Soft knee around threshold.
    pub knee: f32,
}

impl Default for BloomSettings {
    fn default() -> Self {
        Self {
            threshold: 1.0,
            intensity: 0.35,
            knee: 0.2,
        }
    }
}

impl BloomSettings {
    fn sanitized(self) -> Self {
        Self {
            threshold: self.threshold.max(0.0),
            intensity: self.intensity.max(0.0),
            knee: self.knee.max(0.0),
        }
    }
}

/// Post-process settings (tonemap/exposure/bloom).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PostProcessSettings {
    pub exposure: f32,
    pub tonemap: TonemapMode,
    pub bloom: Option<BloomSettings>,
}

impl Default for PostProcessSettings {
    fn default() -> Self {
        Self {
            exposure: 1.0,
            tonemap: TonemapMode::Reinhard,
            bloom: None,
        }
    }
}

impl PostProcessSettings {
    fn sanitized(self) -> Self {
        Self {
            exposure: self.exposure.max(0.0),
            tonemap: self.tonemap,
            bloom: self.bloom.map(BloomSettings::sanitized),
        }
    }
}

/// Bytes reserved for one skin in the shared joint-matrix storage buffer.
/// Each slot has room for every joint the shader can address, so a bind group
/// offset is simply `slot * SKIN_STRIDE`.
const SKIN_STRIDE: u64 = MAX_JOINTS as u64 * 64;

/// Draws meshes with the built-in camera, light and sky setup.
///
/// Call [`begin`](Self::begin), queue some draws, then [`finish`](Self::finish)
/// to record them into the frame:
///
/// ```no_run
/// # use frglib::{Color, Event};
/// # use frglib::gpu::{Camera3D, Renderer3D, WgpuWindow};
/// # use frglib::gpu::glam::Vec3;
/// # fn main() -> Result<(), frglib::gpu::Error> {
/// # let mut window = WgpuWindow::builder("demo").build()?;
/// # let mut renderer = Renderer3D::new(window.gpu());
/// # let camera = Camera3D::perspective(60.0, 0.1, 100.0);
/// # let Some(mut frame) = window.begin_frame()? else { return Ok(()) };
/// renderer.begin(&camera);
/// renderer.draw_cube(Vec3::ZERO, Vec3::ONE, Color::RED);
/// renderer.draw_grid(20, 1.0, Color::WHITE);
/// renderer.finish(&mut frame);
/// # window.present(frame)?;
/// # Ok(())
/// # }
/// ```
///
/// Draws are queued, not encoded immediately: this keeps the render pass in one
/// place and makes it possible to batch the per-draw uniforms. The queue is
/// cleared by both [`begin`](Self::begin) and [`finish`](Self::finish).
///
/// The pass this records clears the colour and depth attachments with the
/// frame's background. Raw `wgpu` passes recorded into the same [`Frame`] should
/// come after it and use `LoadOp::Load`.
pub struct Renderer3D {
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    sample_count: u32,

    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,

    draw_layout: wgpu::BindGroupLayout,
    draw_buffer: wgpu::Buffer,
    draw_bind_group: wgpu::BindGroup,
    draw_capacity: u32,
    draw_stride: u64,

    skin_buffer: wgpu::Buffer,
    skin_capacity: u32,

    pipeline_layout: wgpu::PipelineLayout,
    textured_pipeline_layout: wgpu::PipelineLayout,

    skybox_layout: wgpu::BindGroupLayout,
    skybox_pipeline: wgpu::RenderPipeline,
    skybox_sampler: wgpu::Sampler,
    skybox: Option<Skybox>,
    skybox_bind_group: Option<wgpu::BindGroup>,

    lit_triangles: wgpu::RenderPipeline,
    unlit_triangles: wgpu::RenderPipeline,
    unlit_lines: wgpu::RenderPipeline,
    lit_textured: wgpu::RenderPipeline,
    unlit_textured: wgpu::RenderPipeline,
    transparent_triangles: wgpu::RenderPipeline,
    transparent_lines: wgpu::RenderPipeline,
    transparent_textured: wgpu::RenderPipeline,

    wireframe_pipelines: Option<WireframePipelines>,
    wireframe: bool,
    show_collision: bool,

    custom_pipelines: Vec<CustomPipeline>,

    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    texture_bind_groups: HashMap<u64, wgpu::BindGroup>,

    cube: GpuMesh,
    plane: GpuMesh,
    grid: Option<GridCache>,

    camera: Camera3D,
    lights: Vec<Light>,
    ambient: Color,
    commands: Vec<DrawCommand>,
    line_vertices: Vec<Vertex>,

    motion_blur: Option<MotionBlurSettings>,
    motion_blur_state: Option<MotionBlurState>,
    depth_blit: Option<DepthBlitState>,
    prev_view_proj: Mat4,
    has_prev_view_proj: bool,

    postprocess: Option<PostProcessSettings>,
    postprocess_state: Option<PostProcessState>,
}

struct CustomPipeline {
    triangles: wgpu::RenderPipeline,
    textured: wgpu::RenderPipeline,
    /// Line-mode twins, present only when the device supports them.
    wireframe_triangles: Option<wgpu::RenderPipeline>,
    wireframe_textured: Option<wgpu::RenderPipeline>,
}

/// Line-mode twins of the triangle pipelines, built only when the device
/// supports `POLYGON_MODE_LINE`.
struct WireframePipelines {
    lit: wgpu::RenderPipeline,
    unlit: wgpu::RenderPipeline,
    lit_textured: wgpu::RenderPipeline,
    unlit_textured: wgpu::RenderPipeline,
    transparent: wgpu::RenderPipeline,
    transparent_textured: wgpu::RenderPipeline,
}

struct GridCache {
    slices: u32,
    spacing_bits: u32,
    mesh: GpuMesh,
}

struct DrawCommand {
    mesh: GpuMesh,
    model: Mat4,
    color: [f32; 4],
    material: Material,
    /// Resolved texture binding, when the draw samples a texture.
    texture: Option<wgpu::BindGroup>,
    /// Joint matrices for a skinned draw, stored in one slot of the skin buffer.
    joints: Option<Vec<Mat4>>,
}

struct MotionBlurState {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform_buffer: wgpu::Buffer,
    bind_group: Option<wgpu::BindGroup>,
    bind_group_size: (u32, u32),
    scene_color: Option<wgpu::TextureView>,
    scene_size: (u32, u32),
}

struct DepthBlitState {
    pipeline_single: wgpu::RenderPipeline,
    pipeline_msaa: wgpu::RenderPipeline,
    layout_single: wgpu::BindGroupLayout,
    layout_msaa: wgpu::BindGroupLayout,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MotionBlurUniform {
    inv_view_proj: [[f32; 4]; 4],
    prev_view_proj: [[f32; 4]; 4],
    params: [f32; 4],
    screen: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostUniform {
    params: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BloomExtractUniform {
    values: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlurUniform2 {
    direction: [f32; 4],
}

struct PostProcessState {
    post_pipeline: wgpu::RenderPipeline,
    post_layout: wgpu::BindGroupLayout,
    post_uniform: wgpu::Buffer,
    post_sampler: wgpu::Sampler,

    extract_pipeline: wgpu::RenderPipeline,
    extract_layout: wgpu::BindGroupLayout,
    extract_uniform: wgpu::Buffer,

    blur_pipeline: wgpu::RenderPipeline,
    blur_layout: wgpu::BindGroupLayout,
    blur_uniform_h: wgpu::Buffer,
    blur_uniform_v: wgpu::Buffer,

    scene_color: Option<wgpu::TextureView>,
    compose_color: Option<wgpu::TextureView>,
    bloom_a: Option<wgpu::TextureView>,
    bloom_b: Option<wgpu::TextureView>,
    size: (u32, u32),
    bloom_size: (u32, u32),
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    /// `rgb` is linear colour, `a` is intensity.
    ambient: [f32; 4],
    /// `x` is the number of active lights; the rest pads the vec4.
    light_count: [u32; 4],
    /// `xyz` is the position (point/spot/area) or direction (directional/sun);
    /// `w` is the light kind tag.
    light_position: [[f32; 4]; MAX_LIGHTS],
    /// `xyz` is the direction (directional/sun/spot/area emission direction).
    light_direction: [[f32; 4]; MAX_LIGHTS],
    /// `rgb` is linear colour, `a` is intensity.
    light_color: [[f32; 4]; MAX_LIGHTS],
    /// `x` = range, `y` = inner_cos/area_width, `z` = outer_cos/area_height.
    light_params: [[f32; 4]; MAX_LIGHTS],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DrawUniform {
    model: [[f32; 4]; 4],
    color: [f32; 4],
}

impl Renderer3D {
    /// Builds the pipelines and the built-in meshes.
    ///
    /// The built-in shader is compiled synchronously; a broken shader is a bug
    /// in this crate and shows up as a `wgpu` validation error, not as an
    /// `Err` here.
    pub fn new(gpu: &Gpu) -> Self {
        let device = gpu.device().clone();
        let queue = gpu.queue().clone();
        let format = gpu.format();
        let sample_count = gpu.sample_count();

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("frglib 3d shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/lit.wgsl").into()),
        });

        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frglib camera layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(size_of::<CameraUniform>() as u64),
                },
                count: None,
            }],
        });

        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frglib camera"),
            size: size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frglib camera"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frglib draw layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(size_of::<DrawUniform>() as u64),
                    },
                    count: None,
                },
                // Joint matrices share the draw group so the whole renderer
                // stays within the default limit of four bind groups.
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(SKIN_STRIDE),
                    },
                    count: None,
                },
            ],
        });

        let alignment = device.limits().min_uniform_buffer_offset_alignment as u64;
        let draw_stride = align_up(size_of::<DrawUniform>() as u64, alignment);
        let draw_capacity = 256;
        // Slot zero always holds identity matrices and is reused by every
        // unskinned draw; skinned draws get a slot indexed by queue position.
        let skin_capacity = 16;
        let skin_buffer = create_skin_buffer(&device, skin_capacity);
        write_skin_slot(&queue, &skin_buffer, 0, None);
        let (draw_buffer, draw_bind_group) = create_draw_bindings(
            &device,
            &draw_layout,
            draw_stride,
            draw_capacity,
            size_of::<DrawUniform>() as u64,
            &skin_buffer,
        );

        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frglib 3d texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("frglib 3d sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            lod_min_clamp: 0.0,
            lod_max_clamp: 32.0,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("frglib 3d layout"),
            bind_group_layouts: &[Some(&camera_layout), Some(&draw_layout)],
            immediate_size: 0,
        });

        let textured_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("frglib 3d textured layout"),
                bind_group_layouts: &[
                    Some(&camera_layout),
                    Some(&draw_layout),
                    Some(&texture_layout),
                ],
                immediate_size: 0,
            });

        let skybox_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frglib skybox layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::Cube,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let skybox_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("frglib skybox sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            lod_min_clamp: 0.0,
            lod_max_clamp: 32.0,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        });

        // The skybox binds group 0 (camera) and group 3 (cube map). Groups 1
        // and 2 are the draw and albedo groups, which the skybox does not use.
        let skybox_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("frglib skybox pipeline layout"),
                bind_group_layouts: &[Some(&camera_layout), None, None, Some(&skybox_layout)],
                immediate_size: 0,
            });

        let skybox_pipeline =
            create_skybox_pipeline(&device, &skybox_pipeline_layout, &shader, format, sample_count);

        let lit_triangles = create_pipeline(
            &device,
            &pipeline_layout,
            &shader,
            format,
            wgpu::PrimitiveTopology::TriangleList,
            Some(wgpu::Face::Back),
            true,
            "fs_lit",
            wgpu::PolygonMode::Fill,
            sample_count,
        );
        let unlit_triangles = create_pipeline(
            &device,
            &pipeline_layout,
            &shader,
            format,
            wgpu::PrimitiveTopology::TriangleList,
            Some(wgpu::Face::Back),
            true,
            "fs_unlit",
            wgpu::PolygonMode::Fill,
            sample_count,
        );
        let unlit_lines = create_pipeline(
            &device,
            &pipeline_layout,
            &shader,
            format,
            wgpu::PrimitiveTopology::LineList,
            None,
            true,
            "fs_unlit",
            wgpu::PolygonMode::Fill,
            sample_count,
        );
        let lit_textured = create_pipeline(
            &device,
            &textured_pipeline_layout,
            &shader,
            format,
            wgpu::PrimitiveTopology::TriangleList,
            Some(wgpu::Face::Back),
            true,
            "fs_lit_textured",
            wgpu::PolygonMode::Fill,
            sample_count,
        );
        let unlit_textured = create_pipeline(
            &device,
            &textured_pipeline_layout,
            &shader,
            format,
            wgpu::PrimitiveTopology::TriangleList,
            Some(wgpu::Face::Back),
            true,
            "fs_unlit_textured",
            wgpu::PolygonMode::Fill,
            sample_count,
        );

        // Alpha-blended draws share the unlit shader, but skip depth writes so
        // a glow cannot punch a hole in whatever stands behind it.
        let transparent_triangles = create_pipeline(
            &device,
            &pipeline_layout,
            &shader,
            format,
            wgpu::PrimitiveTopology::TriangleList,
            Some(wgpu::Face::Back),
            false,
            "fs_unlit",
            wgpu::PolygonMode::Fill,
            sample_count,
        );
        let transparent_lines = create_pipeline(
            &device,
            &pipeline_layout,
            &shader,
            format,
            wgpu::PrimitiveTopology::LineList,
            None,
            false,
            "fs_unlit",
            wgpu::PolygonMode::Fill,
            sample_count,
        );
        let transparent_textured = create_pipeline(
            &device,
            &textured_pipeline_layout,
            &shader,
            format,
            wgpu::PrimitiveTopology::TriangleList,
            Some(wgpu::Face::Back),
            false,
            "fs_unlit_textured",
            wgpu::PolygonMode::Fill,
            sample_count,
        );

        // Line-mode twins of the triangle pipelines for `set_wireframe`. They
        // exist only when the device supports non-fill polygon modes; without
        // culling both sides of a triangle contribute their edges.
        let wireframe_pipelines = device
            .features()
            .contains(wgpu::Features::POLYGON_MODE_LINE)
            .then(|| WireframePipelines {
                lit: create_pipeline(
                    &device,
                    &pipeline_layout,
                    &shader,
                    format,
                    wgpu::PrimitiveTopology::TriangleList,
                    None,
                    true,
                    "fs_lit",
                    wgpu::PolygonMode::Line,
                    sample_count,
                ),
                unlit: create_pipeline(
                    &device,
                    &pipeline_layout,
                    &shader,
                    format,
                    wgpu::PrimitiveTopology::TriangleList,
                    None,
                    true,
                    "fs_unlit",
                    wgpu::PolygonMode::Line,
                    sample_count,
                ),
                lit_textured: create_pipeline(
                    &device,
                    &textured_pipeline_layout,
                    &shader,
                    format,
                    wgpu::PrimitiveTopology::TriangleList,
                    None,
                    true,
                    "fs_lit_textured",
                    wgpu::PolygonMode::Line,
                    sample_count,
                ),
                unlit_textured: create_pipeline(
                    &device,
                    &textured_pipeline_layout,
                    &shader,
                    format,
                    wgpu::PrimitiveTopology::TriangleList,
                    None,
                    true,
                    "fs_unlit_textured",
                    wgpu::PolygonMode::Line,
                    sample_count,
                ),
                transparent: create_pipeline(
                    &device,
                    &pipeline_layout,
                    &shader,
                    format,
                    wgpu::PrimitiveTopology::TriangleList,
                    None,
                    false,
                    "fs_unlit",
                    wgpu::PolygonMode::Line,
                    sample_count,
                ),
                transparent_textured: create_pipeline(
                    &device,
                    &textured_pipeline_layout,
                    &shader,
                    format,
                    wgpu::PrimitiveTopology::TriangleList,
                    None,
                    false,
                    "fs_unlit_textured",
                    wgpu::PolygonMode::Line,
                    sample_count,
                ),
            });

        let cube = GpuMesh::upload(&device, &Mesh::cube(1.0));
        let plane = GpuMesh::upload(&device, &Mesh::plane(1.0, 1.0));

        Renderer3D {
            device,
            queue,
            format,
            sample_count,
            camera_buffer,
            camera_bind_group,
            draw_layout,
            draw_buffer,
            draw_bind_group,
            draw_capacity,
            draw_stride,
            skin_buffer,
            skin_capacity,
            pipeline_layout,
            textured_pipeline_layout,
            skybox_layout,
            skybox_pipeline,
            skybox_sampler,
            skybox: None,
            skybox_bind_group: None,
            lit_triangles,
            unlit_triangles,
            unlit_lines,
            lit_textured,
            unlit_textured,
            transparent_triangles,
            transparent_lines,
            transparent_textured,
            wireframe_pipelines,
            wireframe: false,
            show_collision: false,
            custom_pipelines: Vec::new(),
            texture_layout,
            sampler,
            texture_bind_groups: HashMap::new(),
            cube,
            plane,
            grid: None,
            camera: Camera3D::perspective(60.0, 0.1, 500.0),
            // Keep the historical single directional light until the caller
            // sets their own. `clear_lights` starts an empty scene.
            lights: vec![Light::directional(
                Vec3::new(-0.4, -1.0, -0.3),
                Color::WHITE,
            )],
            ambient: Color::rgb(46, 46, 46), // ~0.18 in sRGB
            commands: Vec::new(),
            line_vertices: Vec::new(),

            motion_blur: None,
            motion_blur_state: None,
            depth_blit: None,
            prev_view_proj: Mat4::IDENTITY,
            has_prev_view_proj: false,

            postprocess: None,
            postprocess_state: None,
        }
    }

    /// Creates a custom material from a WGSL shader.
    ///
    /// The shader must provide the same entry points as the built-in one:
    /// `vs_main`, `fs_main` and `fs_main_textured`. It can use the same bind
    /// groups (0 for camera, 1 for draw and joint matrices, 2 for texture) and
    /// the same six vertex attributes as [`Vertex`].
    ///
    /// The returned `Material` can be passed to `draw_mesh_with`.
    pub fn create_material(&mut self, source: &str) -> Material {
        let full_source = format!(
            "{}\n{}",
            include_str!("shaders/lit.wgsl")
                .split("@vertex")
                .next()
                .unwrap(),
            source
        );

        let shader = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("frglib custom shader"),
                source: wgpu::ShaderSource::Wgsl(full_source.into()),
            });

        let triangles = create_pipeline(
            &self.device,
            &self.pipeline_layout,
            &shader,
            self.format,
            wgpu::PrimitiveTopology::TriangleList,
            Some(wgpu::Face::Back),
            true,
            "fs_main",
            wgpu::PolygonMode::Fill,
            self.sample_count,
        );

        let textured = create_pipeline(
            &self.device,
            &self.textured_pipeline_layout,
            &shader,
            self.format,
            wgpu::PrimitiveTopology::TriangleList,
            Some(wgpu::Face::Back),
            true,
            "fs_main_textured",
            wgpu::PolygonMode::Fill,
            self.sample_count,
        );

        let wireframe = self
            .device
            .features()
            .contains(wgpu::Features::POLYGON_MODE_LINE);
        let wireframe_triangles = wireframe.then(|| {
            create_pipeline(
                &self.device,
                &self.pipeline_layout,
                &shader,
                self.format,
                wgpu::PrimitiveTopology::TriangleList,
                None,
                true,
                "fs_main",
                wgpu::PolygonMode::Line,
                self.sample_count,
            )
        });
        let wireframe_textured = wireframe.then(|| {
            create_pipeline(
                &self.device,
                &self.textured_pipeline_layout,
                &shader,
                self.format,
                wgpu::PrimitiveTopology::TriangleList,
                None,
                true,
                "fs_main_textured",
                wgpu::PolygonMode::Line,
                self.sample_count,
            )
        });

        let id = self.custom_pipelines.len() as u32;
        self.custom_pipelines.push(CustomPipeline {
            triangles,
            textured,
            wireframe_triangles,
            wireframe_textured,
        });

        Material::Custom(id)
    }

    /// Compiles one of the ready-made [`ShaderPreset`] styles into a material.
    ///
    /// This is a thin wrapper around [`create_material`](Self::create_material):
    /// the preset already contains `vs_main`, `fs_main` and `fs_main_textured`.
    /// Compile a preset once, then reuse the returned material every frame.
    ///
    /// ```no_run
    /// # use frglib::gpu::{Renderer3D, ShaderPreset};
    /// # let mut renderer: Renderer3D = unimplemented!();
    /// let toon = renderer.create_preset_material(ShaderPreset::Toon);
    /// renderer.draw_cube_with(
    ///     frglib::gpu::glam::Vec3::ZERO,
    ///     frglib::gpu::glam::Vec3::ONE,
    ///     toon,
    ///     frglib::Color::RED,
    /// );
    /// ```
    pub fn create_preset_material(&mut self, preset: ShaderPreset) -> Material {
        let source = preset.source();
        self.create_material(&source)
    }

    /// Uploads caller geometry to the GPU.
    ///
    /// The returned handle can be cloned and kept across frames; the buffers
    /// are reference-counted, not copied.
    pub fn create_mesh(&self, mesh: &Mesh) -> GpuMesh {
        GpuMesh::upload(&self.device, mesh)
    }

    /// Uploads an [`Image`] as a texture this renderer can sample.
    ///
    /// The result can be passed to [`draw_mesh_textured`](Self::draw_mesh_textured)
    /// any number of times and across frames. For a model loaded from OBJ, this
    /// is the picture its `vt` coordinates point into.
    pub fn create_texture(&self, image: &Image) -> Result<Texture, Error> {
        let (width, height) = image.size();
        let pixels = super::texture::image_rgba8(image)?;
        self.create_texture_rgba8(width, height, &pixels)
    }

    /// Uploads tightly packed RGBA8 pixels as a texture.
    ///
    /// `pixels` must be exactly `width * height * 4` bytes, one row after
    /// another from top to bottom.
    pub fn create_texture_rgba8(
        &self,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<Texture, Error> {
        Texture::upload(&self.device, &self.queue, width, height, pixels)
    }

    /// Builds a skybox from an equirectangular panorama.
    ///
    /// This is the same as [`Skybox::from_equirectangular`], using the device
    /// this renderer already holds. The result can be passed to
    /// [`set_skybox`](Self::set_skybox).
    pub fn create_skybox(&self, image: &Image) -> Result<Skybox, Error> {
        let (width, height) = image.size();
        let pixels = super::texture::image_rgba8(image)?;
        Skybox::from_equirectangular_pixels(&self.device, &self.queue, width, height, &pixels)
    }

    /// Uploads a whole [`GltfModel`] to the GPU.
    ///
    /// Every unique primitive becomes a mesh, every decoded image a texture.
    /// The returned handle can be cloned and drawn across frames.
    ///
    /// ```no_run
    /// use frglib::gpu::{GltfModel, Renderer3D};
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let renderer: Renderer3D = todo!();
    /// let model = GltfModel::from_file("models/robot.glb")?;
    /// let gpu_model = renderer.create_gltf(&model)?;
    /// # let _ = gpu_model;
    /// # Ok(())
    /// # }
    /// ```
    pub fn create_gltf(&self, model: &GltfModel) -> Result<GpuGltfModel, Error> {
        let primitives = model
            .primitives
            .iter()
            .map(|primitive| GpuGltfPrimitive {
                mesh: self.create_mesh(&primitive.mesh),
                material: primitive.material,
            })
            .collect();

        let textures = model
            .images
            .iter()
            .map(|image| self.create_texture_rgba8(image.width, image.height, &image.rgba8))
            .collect::<Result<_, _>>()?;

        let bind_pose = model
            .skins
            .iter()
            .enumerate()
            .map(|(index, _)| model.bind_pose(index).unwrap_or_default())
            .collect();

        Ok(GpuGltfModel {
            primitives,
            instances: model.instances.clone(),
            materials: model.materials.clone(),
            textures,
            bind_pose,
        })
    }

    /// Starts a frame against `camera`, discarding anything queued before.
    pub fn begin(&mut self, camera: &Camera3D) {
        self.camera = *camera;
        self.commands.clear();
        self.line_vertices.clear();
    }

    /// Replaces every light in the scene.
    ///
    /// At most [`MAX_LIGHTS`] are kept; extra entries are dropped. An empty
    /// iterator leaves only the ambient term, so a dark scene is possible on
    /// purpose. The built-in default is one white directional light.
    pub fn set_lights(&mut self, lights: impl IntoIterator<Item = Light>) {
        self.lights = lights.into_iter().take(MAX_LIGHTS).collect();
    }

    /// Adds one light to the scene.
    ///
    /// Lights persist across frames until [`clear_lights`](Self::clear_lights)
    /// or [`set_lights`](Self::set_lights) replaces them. Once [`MAX_LIGHTS`]
    /// are present, further lights are ignored.
    pub fn add_light(&mut self, light: Light) {
        if self.lights.len() < MAX_LIGHTS {
            self.lights.push(light);
        }
    }

    /// Removes every light, leaving only the ambient term.
    pub fn clear_lights(&mut self) {
        self.lights.clear();
    }

    /// The lights currently used by lit draws.
    pub fn lights(&self) -> &[Light] {
        &self.lights
    }

    /// Sets the global ambient light colour.
    ///
    /// The default is a dark grey (~0.18 linear), which keeps the shadowed
    /// sides of objects from being pitch black.
    pub fn set_ambient(&mut self, color: Color) {
        self.ambient = color;
    }

    /// The current global ambient light colour.
    pub fn ambient(&self) -> Color {
        self.ambient
    }

    /// Enables or disables camera motion blur.
    ///
    /// When set, the 3D scene is rendered into an offscreen target and then
    /// composited to the frame with a screen-space blur based on camera motion.
    /// A 2D overlay drawn after [`finish`](Self::finish) is not blurred.
    pub fn set_motion_blur(&mut self, settings: Option<MotionBlurSettings>) {
        self.motion_blur = settings.map(MotionBlurSettings::sanitized);
        if self.motion_blur.is_none() {
            // Reset history so re-enabling doesn't create a jump from an old frame.
            self.has_prev_view_proj = false;
        }
    }

    /// Current camera motion blur settings.
    pub fn motion_blur(&self) -> Option<MotionBlurSettings> {
        self.motion_blur
    }

    /// Enables or disables post-processing (tonemap/exposure/bloom).
    pub fn set_postprocess(&mut self, settings: Option<PostProcessSettings>) {
        self.postprocess = settings.map(PostProcessSettings::sanitized);
    }

    /// Current post-processing settings.
    pub fn postprocess(&self) -> Option<PostProcessSettings> {
        self.postprocess
    }

    /// Draws triangle geometry as a wireframe instead of filled surfaces.
    ///
    /// A debug view: every triangle of every mesh — including glTF models —
    /// shows only its edges, in the colour the draw already uses. Lines and
    /// the skybox are unaffected. The toggle persists across frames until
    /// changed again.
    ///
    /// Needs the `POLYGON_MODE_LINE` device feature (Vulkan, Metal, DX12).
    /// Where the adapter does not offer it — GLES, for instance — this is a
    /// no-op and [`wireframe`](Self::wireframe) stays `false`; check
    /// [`wireframe_supported`](Self::wireframe_supported) to tell the cases
    /// apart.
    pub fn set_wireframe(&mut self, enabled: bool) {
        self.wireframe = enabled && self.wireframe_pipelines.is_some();
    }

    /// Whether triangle geometry is currently drawn as a wireframe.
    pub fn wireframe(&self) -> bool {
        self.wireframe
    }

    /// Whether this device can draw wireframes at all.
    pub fn wireframe_supported(&self) -> bool {
        self.wireframe_pipelines.is_some()
    }

    /// Engine debug toggle: whether collision outlines should be drawn.
    ///
    /// Works like a console `show collision` command: the renderer keeps the
    /// flag across frames, and the scene code acts on it — while it is on,
    /// queue a [`draw_circle`](Self::draw_circle),
    /// [`draw_sphere`](Self::draw_sphere) or [`draw_box`](Self::draw_box)
    /// for every collider. The engine does not know the game's colliders,
    /// so what to outline is up to the caller.
    ///
    /// Toggle it from anywhere in code or bind it to a key; it is off by
    /// default and survives frame boundaries.
    pub fn set_show_collision(&mut self, enabled: bool) {
        self.show_collision = enabled;
    }

    /// Whether the collision debug layer is currently enabled.
    pub fn show_collision(&self) -> bool {
        self.show_collision
    }

    /// Sets the background cube map drawn behind the scene.
    ///
    /// The skybox is drawn first in every [`finish`](Self::finish), so it fills
    /// whatever the frame's clear leaves and the scene is drawn on top. It
    /// ignores the world position and only follows the camera's rotation.
    pub fn set_skybox(&mut self, skybox: Skybox) {
        self.skybox_bind_group = Some(create_skybox_bind_group(
            &self.device,
            &self.skybox_layout,
            &self.skybox_sampler,
            skybox.view(),
        ));
        self.skybox = Some(skybox);
    }

    /// Removes the skybox, leaving the frame's clear colour.
    pub fn clear_skybox(&mut self) {
        self.skybox = None;
        self.skybox_bind_group = None;
    }

    /// The skybox currently drawn, if any.
    pub fn skybox(&self) -> Option<&Skybox> {
        self.skybox.as_ref()
    }

    /// Queues a lit mesh draw.
    pub fn draw_mesh(&mut self, mesh: &GpuMesh, transform: Mat4, color: Color) {
        self.draw_mesh_with(mesh, transform, Material::Lit, color);
    }

    /// Queues a mesh draw with an explicit [`Material`].
    pub fn draw_mesh_with(
        &mut self,
        mesh: &GpuMesh,
        transform: Mat4,
        material: Material,
        color: Color,
    ) {
        self.queue_mesh(mesh, transform, color_to_linear(color), material, None);
    }

    /// Queues a lit mesh draw that samples `texture`.
    ///
    /// The vertex colours and the `color` argument multiply the sampled texel,
    /// so pass [`Color::WHITE`] to show the image unchanged. Texture
    /// coordinates come from the mesh: OBJ models carry them, and the built-in
    /// cube and plane map the image onto every face.
    pub fn draw_mesh_textured(
        &mut self,
        mesh: &GpuMesh,
        texture: &Texture,
        transform: Mat4,
        color: Color,
    ) {
        self.draw_mesh_textured_with(mesh, texture, transform, Material::Lit, color);
    }

    /// Queues a textured mesh draw with an explicit [`Material`].
    pub fn draw_mesh_textured_with(
        &mut self,
        mesh: &GpuMesh,
        texture: &Texture,
        transform: Mat4,
        material: Material,
        color: Color,
    ) {
        let bind_group = self.texture_bind_group(texture);
        self.queue_mesh(
            mesh,
            transform,
            color_to_linear(color),
            material,
            Some(bind_group),
        );
    }

    /// Queues every instance of a [`GpuGltfModel`].
    ///
    /// `transform` is applied on top of each node's own world transform, so it
    /// can place, rotate or scale the whole scene. Materials contribute their
    /// base-colour factor and texture; `KHR_materials_unlit` materials use the
    /// unlit pipeline.
    ///
    /// ```no_run
    /// use frglib::gpu::glam::Mat4;
    /// # use frglib::gpu::{GpuGltfModel, Renderer3D};
    /// # fn draw(renderer: &mut Renderer3D, model: &GpuGltfModel) {
    /// renderer.draw_gltf(model, Mat4::IDENTITY);
    /// # }
    /// ```
    pub fn draw_gltf(&mut self, model: &GpuGltfModel, transform: Mat4) {
        self.queue_gltf(model, transform, None);
    }

    /// Queues every instance of a [`GpuGltfModel`] with an explicit [`Material`].
    ///
    /// Unlike [`draw_gltf`](Self::draw_gltf), the material stored in the file is
    /// ignored: every primitive uses `material`. The base-colour factor and
    /// texture of each primitive are still applied, so forcing
    /// [`Material::Unlit`] only changes how the model is lit.
    pub fn draw_gltf_with(&mut self, model: &GpuGltfModel, transform: Mat4, material: Material) {
        self.queue_gltf(model, transform, Some(material));
    }

    /// Queues a glTF model posed by `player`.
    ///
    /// Call [`GltfAnimationPlayer::update`](super::GltfAnimationPlayer::update)
    /// once per frame before this. Skinned primitives use the player's joint
    /// matrices and ignore their node transform; unskinned ones follow the
    /// animated node transform. `transform` still places the whole model.
    pub fn draw_gltf_animated(
        &mut self,
        model: &GpuGltfModel,
        player: &GltfAnimationPlayer,
        transform: Mat4,
    ) {
        self.queue_gltf_animated(model, player, transform, None);
    }

    /// Like [`draw_gltf_animated`](Self::draw_gltf_animated), with a material override.
    pub fn draw_gltf_animated_with(
        &mut self,
        model: &GpuGltfModel,
        player: &GltfAnimationPlayer,
        transform: Mat4,
        material: Material,
    ) {
        self.queue_gltf_animated(model, player, transform, Some(material));
    }

    fn queue_gltf(
        &mut self,
        model: &GpuGltfModel,
        transform: Mat4,
        material_override: Option<Material>,
    ) {
        self.queue_gltf_inner(model, None, transform, material_override);
    }

    fn queue_gltf_animated(
        &mut self,
        model: &GpuGltfModel,
        player: &GltfAnimationPlayer,
        transform: Mat4,
        material_override: Option<Material>,
    ) {
        self.queue_gltf_inner(model, Some(player), transform, material_override);
    }

    fn queue_gltf_inner(
        &mut self,
        model: &GpuGltfModel,
        player: Option<&GltfAnimationPlayer>,
        transform: Mat4,
        material_override: Option<Material>,
    ) {
        for instance in &model.instances {
            let Some(primitive) = model.primitives.get(instance.primitive) else {
                continue;
            };

            // glTF skinned meshes are positioned entirely by their joints; the
            // transform on the mesh node is not part of the skinning equation.
            let skin = instance.skin;
            let node_transform = player
                .and_then(|player| player.node_transform(instance.node))
                .unwrap_or(instance.transform);
            let placement = if skin.is_some() {
                transform
            } else {
                transform * node_transform
            };
            let joints = skin.and_then(|skin| {
                player
                    .and_then(|player| player.joint_matrices(skin))
                    .or_else(|| model.bind_pose.get(skin).map(Vec::as_slice))
                    .map(|matrices| matrices.to_vec())
            });

            let (color, material, texture) = match primitive
                .material
                .and_then(|index| model.materials.get(index))
            {
                Some(material) => (
                    material.base_color,
                    if material.unlit {
                        Material::Unlit
                    } else {
                        Material::Lit
                    },
                    material
                        .base_color_texture
                        .and_then(|index| model.textures.get(index)),
                ),
                None => ([1.0; 4], Material::Lit, None),
            };
            let material = material_override.unwrap_or(material);

            match texture {
                Some(texture) => {
                    let bind_group = self.texture_bind_group(texture);
                    self.queue_mesh_skinned(
                        &primitive.mesh,
                        placement,
                        color,
                        material,
                        Some(bind_group),
                        joints,
                    );
                }
                None => self.queue_mesh_skinned(
                    &primitive.mesh,
                    placement,
                    color,
                    material,
                    None,
                    joints,
                ),
            }
        }
    }

    /// Queues a textured unit cube moved and scaled into place.
    pub fn draw_cube_textured(
        &mut self,
        center: Vec3,
        size: Vec3,
        texture: &Texture,
        color: Color,
    ) {
        let model = Mat4::from_translation(center) * Mat4::from_scale(size);
        let cube = self.cube.clone();
        self.draw_mesh_textured(&cube, texture, model, color);
    }

    /// Queues a textured flat XZ quad, scaled by `size`.
    pub fn draw_plane_textured(
        &mut self,
        center: Vec3,
        size: Vec2,
        texture: &Texture,
        color: Color,
    ) {
        let model =
            Mat4::from_translation(center) * Mat4::from_scale(Vec3::new(size.x, 1.0, size.y));
        let plane = self.plane.clone();
        self.draw_mesh_textured(&plane, texture, model, color);
    }

    /// Queues a unit cube moved and scaled into place.
    pub fn draw_cube(&mut self, center: Vec3, size: Vec3, color: Color) {
        self.draw_cube_with(center, size, Material::Lit, color);
    }

    /// Queues a unit cube with an explicit [`Material`].
    pub fn draw_cube_with(&mut self, center: Vec3, size: Vec3, material: Material, color: Color) {
        let model = Mat4::from_translation(center) * Mat4::from_scale(size);
        self.draw_cube_model_with(model, material, color);
    }

    /// Queues the unit cube with an arbitrary model matrix, for rotation.
    pub fn draw_cube_model(&mut self, model: Mat4, color: Color) {
        self.draw_cube_model_with(model, Material::Lit, color);
    }

    /// Queues the unit cube with an arbitrary model matrix and explicit
    /// [`Material`], for rotation.
    pub fn draw_cube_model_with(&mut self, model: Mat4, material: Material, color: Color) {
        let cube = self.cube.clone();
        self.draw_mesh_with(&cube, model, material, color);
    }

    /// Queues a flat XZ quad, scaled by `size`.
    pub fn draw_plane(&mut self, center: Vec3, size: Vec2, color: Color) {
        let model =
            Mat4::from_translation(center) * Mat4::from_scale(Vec3::new(size.x, 1.0, size.y));
        let plane = self.plane.clone();
        self.draw_mesh(&plane, model, color);
    }

    /// Queues a wireframe grid in the XZ plane.
    ///
    /// The mesh is cached; asking for the same `slices` and `spacing` again
    /// reuses the buffers.
    pub fn draw_grid(&mut self, slices: u32, spacing: f32, color: Color) {
        let grid = self.grid_mesh(slices, spacing);
        self.commands.push(DrawCommand {
            mesh: grid,
            model: Mat4::IDENTITY,
            color: color_to_linear(color),
            material: Material::Unlit,
            texture: None,
            joints: None,
        });
    }

    /// Queues one line segment.
    ///
    /// Lines issued this way are batched into a single buffer per frame, so a
    /// few hundred debug lines do not create a buffer each.
    pub fn draw_line(&mut self, from: Vec3, to: Vec3, color: Color) {
        let normal = [0.0, 1.0, 0.0];
        let color = color_to_linear(color);
        self.line_vertices
            .push(Vertex::with_color(from.to_array(), normal, color));
        self.line_vertices
            .push(Vertex::with_color(to.to_array(), normal, color));
    }

    /// Queues a connected polyline through `points`.
    pub fn draw_lines(&mut self, points: &[Vec3], color: Color) {
        for pair in points.windows(2) {
            self.draw_line(pair[0], pair[1], color);
        }
    }

    /// Queues a wireframe circle in the XZ plane.
    ///
    /// A debug ring on the ground: draw it at a sphere collider's centre with
    /// the collider's radius to see exactly where a hit registers. Like
    /// [`draw_line`](Self::draw_line), it joins the frame's shared line buffer.
    pub fn draw_circle(&mut self, center: Vec3, radius: f32, color: Color) {
        self.draw_ring(center, radius, Vec3::X, Vec3::Z, color);
    }

    /// Queues a wireframe sphere: three orthogonal rings through `center`.
    ///
    /// The outline of a sphere collider, readable from any camera angle.
    pub fn draw_sphere(&mut self, center: Vec3, radius: f32, color: Color) {
        self.draw_ring(center, radius, Vec3::X, Vec3::Z, color);
        self.draw_ring(center, radius, Vec3::X, Vec3::Y, color);
        self.draw_ring(center, radius, Vec3::Y, Vec3::Z, color);
    }

    /// Queues the twelve edges of an axis-aligned box.
    ///
    /// The outline of an AABB collider: `center` is the middle of the box and
    /// `size` its full extent along each axis.
    pub fn draw_box(&mut self, center: Vec3, size: Vec3, color: Color) {
        let half = size * 0.5;
        let corners = [
            center + Vec3::new(-half.x, -half.y, -half.z),
            center + Vec3::new(half.x, -half.y, -half.z),
            center + Vec3::new(half.x, -half.y, half.z),
            center + Vec3::new(-half.x, -half.y, half.z),
            center + Vec3::new(-half.x, half.y, -half.z),
            center + Vec3::new(half.x, half.y, -half.z),
            center + Vec3::new(half.x, half.y, half.z),
            center + Vec3::new(-half.x, half.y, half.z),
        ];

        // Bottom ring, top ring, then the four vertical edges.
        self.draw_lines(
            &[corners[0], corners[1], corners[2], corners[3], corners[0]],
            color,
        );
        self.draw_lines(
            &[corners[4], corners[5], corners[6], corners[7], corners[4]],
            color,
        );
        for i in 0..4 {
            self.draw_line(corners[i], corners[i + 4], color);
        }
    }

    /// One closed ring of 48 segments spanned by two unit axes.
    fn draw_ring(&mut self, center: Vec3, radius: f32, u: Vec3, v: Vec3, color: Color) {
        const SEGMENTS: u32 = 48;

        let mut points = Vec::with_capacity(SEGMENTS as usize + 1);
        for i in 0..=SEGMENTS {
            let angle = TAU * i as f32 / SEGMENTS as f32;
            points.push(center + (u * angle.cos() + v * angle.sin()) * radius);
        }
        self.draw_lines(&points, color);
    }

    /// Records the queued draws into `frame` and clears the queue.
    pub fn finish(&mut self, frame: &mut Frame) {
        if !self.line_vertices.is_empty() {
            let mesh = Mesh::from_line_list(std::mem::take(&mut self.line_vertices));
            let gpu = GpuMesh::upload(&self.device, &mesh);
            self.commands.push(DrawCommand {
                mesh: gpu,
                model: Mat4::IDENTITY,
                color: [1.0; 4],
                material: Material::Unlit,
                texture: None,
                joints: None,
            });
        }

        self.ensure_draw_capacity(self.commands.len() as u32);

        let Frame {
            encoder,
            color,
            msaa_color,
            depth,
            depth_sample,
            background,
            size,
            sample_count,
            ..
        } = frame;

        let aspect = *size;
        let aspect = aspect.0 as f32 / aspect.1.max(1) as f32;

        let mut light_position = [[0.0f32; 4]; MAX_LIGHTS];
        let mut light_direction = [[0.0f32; 4]; MAX_LIGHTS];
        let mut light_color = [[0.0f32; 4]; MAX_LIGHTS];
        let mut light_params = [[0.0f32; 4]; MAX_LIGHTS];

        for (index, light) in self.lights.iter().take(MAX_LIGHTS).enumerate() {
            match light.kind {
                LightKind::Directional { direction } => {
                    let direction = direction.normalize_or_zero();
                    // A zero vector would turn into NaN in the shader; aim a
                    // broken light straight down instead.
                    let direction = if direction == Vec3::ZERO {
                        Vec3::NEG_Y
                    } else {
                        direction
                    };
                    light_position[index] = direction.extend(0.0).to_array();
                    light_direction[index] = direction.extend(0.0).to_array();
                }
                LightKind::Sun { direction } => {
                    let direction = direction.normalize_or_zero();
                    let direction = if direction == Vec3::ZERO {
                        Vec3::NEG_Y
                    } else {
                        direction
                    };
                    light_position[index] = direction.extend(3.0).to_array();
                    light_direction[index] = direction.extend(0.0).to_array();
                }
                LightKind::Point { position, range } => {
                    light_position[index] = position.extend(1.0).to_array();
                    light_params[index][0] = range.max(0.0);
                }
                LightKind::Spot {
                    position,
                    direction,
                    range,
                    inner_angle,
                    outer_angle,
                } => {
                    let direction = direction.normalize_or_zero();
                    let direction = if direction == Vec3::ZERO {
                        Vec3::NEG_Y
                    } else {
                        direction
                    };
                    let inner = inner_angle.max(0.0);
                    let outer = outer_angle.max(inner);
                    light_position[index] = position.extend(2.0).to_array();
                    light_direction[index] = direction.extend(0.0).to_array();
                    light_params[index][0] = range.max(0.0);
                    light_params[index][1] = inner.cos();
                    light_params[index][2] = outer.cos();
                }
                LightKind::Area {
                    position,
                    direction,
                    range,
                    size,
                } => {
                    let direction = direction.normalize_or_zero();
                    let direction = if direction == Vec3::ZERO {
                        Vec3::NEG_Y
                    } else {
                        direction
                    };
                    light_position[index] = position.extend(4.0).to_array();
                    light_direction[index] = direction.extend(0.0).to_array();
                    light_params[index][0] = range.max(0.0);
                    light_params[index][1] = size.x.max(0.0);
                    light_params[index][2] = size.y.max(0.0);
                }
            }

            let color = color_to_linear(light.color);
            light_color[index] = [color[0], color[1], color[2], light.intensity.max(0.0)];
        }

        let view_proj = self.camera.view_projection(aspect);

        let camera_uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
            inv_view_proj: view_proj.inverse().to_cols_array_2d(),
            camera_pos: self.camera.position.extend(1.0).to_array(),
            ambient: color_to_linear(self.ambient),
            light_count: [self.lights.len().min(MAX_LIGHTS) as u32, 0, 0, 0],
            light_position,
            light_direction,
            light_color,
            light_params,
        };
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&camera_uniform));

        for (index, command) in self.commands.iter().enumerate() {
            let uniform = DrawUniform {
                model: command.model.to_cols_array_2d(),
                color: command.color,
            };
            self.queue.write_buffer(
                &self.draw_buffer,
                index as u64 * self.draw_stride,
                bytemuck::bytes_of(&uniform),
            );
            if let Some(joints) = &command.joints {
                write_skin_slot(&self.queue, &self.skin_buffer, index + 1, Some(joints));
            }
        }

        // Opaque geometry first, then alpha-blended draws from far to near.
        // The order is separate from the command indices because the uniform
        // buffer is indexed by the original queue position.
        let order = self.draw_order();

        let blur_settings = self.motion_blur.filter(|s| s.strength > 0.0 && s.samples > 1);
        let post_settings = self.postprocess;
        let use_motion_blur = blur_settings.is_some();
        let use_postprocess = post_settings.is_some();

        if use_postprocess {
            self.ensure_postprocess_targets(*size);
        } else if use_motion_blur {
            self.ensure_motion_blur_targets(*size, &*depth_sample);
        }

        // Select scene render target.
        let scene_color_view: &wgpu::TextureView = if use_postprocess {
            self.postprocess_state.as_ref().and_then(|s| s.scene_color.as_ref()).unwrap()
        } else if use_motion_blur {
            self.motion_blur_state.as_ref().and_then(|s| s.scene_color.as_ref()).unwrap_or(&*color)
        } else {
            &*color
        };

        {
            let (scene_view, scene_resolve) = if *sample_count > 1 {
                (msaa_color.as_ref().expect("msaa color view missing"), Some(scene_color_view as &wgpu::TextureView))
            } else {
                (scene_color_view, None)
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frglib 3d"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: scene_view,
                    resolve_target: scene_resolve,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(super::color_to_wgpu(*background)),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &*depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            pass.set_bind_group(0, &self.camera_bind_group, &[]);

            if let Some(skybox) = &self.skybox_bind_group {
                pass.set_pipeline(&self.skybox_pipeline);
                pass.set_bind_group(3, skybox, &[]);
                pass.draw(0..3, 0..1);
            }

            for index in order {
                let command = &self.commands[index];
                let textured = command.texture.is_some()
                    && command.mesh.topology == wgpu::PrimitiveTopology::TriangleList;
                let pipeline = self.pipeline_for(command.material, command.mesh.topology, textured);

                pass.set_pipeline(pipeline);
                let skin_slot = if command.joints.is_some() { index + 1 } else { 0 };
                pass.set_bind_group(
                    1,
                    &self.draw_bind_group,
                    &[
                        (index as u64 * self.draw_stride) as u32,
                        (skin_slot as u64 * SKIN_STRIDE) as u32,
                    ],
                );

                if textured {
                    if let Some(texture) = &command.texture {
                        pass.set_bind_group(2, texture, &[]);
                    }
                }

                pass.set_vertex_buffer(0, command.mesh.vertex_buffer.slice(..));
                match &command.mesh.index_buffer {
                    Some(indices) => {
                        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..command.mesh.index_count, 0, 0..1);
                    }
                    None => pass.draw(0..command.mesh.vertex_count, 0..1),
                }
            }
        }

        // Motion blur stage.
        let mut post_source_is_compose = false;
        if let Some(settings) = blur_settings {
            // Resolve depth to single-sample float texture for sampling.
            self.resolve_depth_to_sample(encoder, &*depth, &*depth_sample, *sample_count);

            let prev_view_proj = if self.has_prev_view_proj { self.prev_view_proj } else { view_proj };
            let uniform = MotionBlurUniform {
                inv_view_proj: view_proj.inverse().to_cols_array_2d(),
                prev_view_proj: prev_view_proj.to_cols_array_2d(),
                params: [settings.strength, settings.samples as f32, settings.max_velocity, 0.0],
                screen: [size.0 as f32, size.1 as f32, 1.0 / size.0.max(1) as f32, 1.0 / size.1.max(1) as f32],
            };

            if use_postprocess {
                self.ensure_motion_blur_state();
                let scene_view = self.postprocess_state.as_ref().unwrap().scene_color.as_ref().unwrap();
                let blur_state = self.motion_blur_state.as_ref().unwrap();
                self.queue.write_buffer(&blur_state.uniform_buffer, 0, bytemuck::bytes_of(&uniform));
                let blur_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("frglib motion blur bind group (post)"),
                    layout: &blur_state.layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: blur_state.uniform_buffer.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(scene_view) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&blur_state.sampler) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&*depth_sample) },
                    ],
                });
                let target = self.postprocess_state.as_ref().unwrap().compose_color.as_ref().unwrap();
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("frglib motion blur"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&blur_state.pipeline);
                pass.set_bind_group(0, &blur_bg, &[]);
                pass.draw(0..3, 0..1);
                post_source_is_compose = true;
            } else {
                // Existing motion-blur-only path (renders to swapchain).
                self.ensure_motion_blur_targets(*size, &*depth_sample);
                let state = self.motion_blur_state.as_ref().unwrap();
                self.queue.write_buffer(&state.uniform_buffer, 0, bytemuck::bytes_of(&uniform));
                // Rebuild bind group in case depth_sample view identity changed by resize.
                let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("frglib motion blur bind group"),
                    layout: &state.layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: state.uniform_buffer.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(state.scene_color.as_ref().unwrap()) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&state.sampler) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&*depth_sample) },
                    ],
                });
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("frglib motion blur"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &*color,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&state.pipeline);
                pass.set_bind_group(0, &bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        // Postprocess (tonemap/bloom) stage.
        if let Some(settings) = post_settings {
            let (scene_view, bloom_a, bloom_b, bloom_size) = {
                let s = self.postprocess_state.as_ref().unwrap();
                let src = if post_source_is_compose { s.compose_color.as_ref().unwrap() } else { s.scene_color.as_ref().unwrap() };
                (src as *const wgpu::TextureView, s.bloom_a.as_ref().unwrap() as *const wgpu::TextureView, s.bloom_b.as_ref().unwrap() as *const wgpu::TextureView, s.bloom_size)
            };
            // SAFETY: pointers come from stable fields in postprocess_state which is not mutated here.
            let scene_view: &wgpu::TextureView = unsafe { &*scene_view };
            let bloom_a: &wgpu::TextureView = unsafe { &*bloom_a };
            let bloom_b: &wgpu::TextureView = unsafe { &*bloom_b };

            let bloom_enabled = settings.bloom.is_some();
            if let Some(bloom) = settings.bloom {
                // Extract bright pixels into bloom_a.
                let extract_uniform = BloomExtractUniform { values: [bloom.threshold, bloom.knee, 0.0, 0.0] };
                let s = self.postprocess_state.as_ref().unwrap();
                self.queue.write_buffer(&s.extract_uniform, 0, bytemuck::bytes_of(&extract_uniform));
                let extract_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("frglib bloom extract bg"),
                    layout: &s.extract_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: s.extract_uniform.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(scene_view) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&s.post_sampler) },
                    ],
                });
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("frglib bloom extract"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: bloom_a,
                            resolve_target: None,
                            depth_slice: None,
                            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                        })],
                        depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
                    });
                    pass.set_pipeline(&s.extract_pipeline);
                    pass.set_bind_group(0, &extract_bg, &[]);
                    pass.draw(0..3, 0..1);
                }

                // Blur ping-pong.
                let texel = (1.0 / bloom_size.0.max(1) as f32, 1.0 / bloom_size.1.max(1) as f32);
                let blur_h = BlurUniform2 { direction: [texel.0, 0.0, 0.0, 0.0] };
                let blur_v = BlurUniform2 { direction: [0.0, texel.1, 0.0, 0.0] };
                self.queue.write_buffer(&s.blur_uniform_h, 0, bytemuck::bytes_of(&blur_h));
                self.queue.write_buffer(&s.blur_uniform_v, 0, bytemuck::bytes_of(&blur_v));

                let blur_bg_h = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("frglib blur h"),
                    layout: &s.blur_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: s.blur_uniform_h.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(bloom_a) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&s.post_sampler) },
                    ],
                });
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("frglib blur h"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: bloom_b,
                            resolve_target: None,
                            depth_slice: None,
                            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                        })],
                        depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
                    });
                    pass.set_pipeline(&s.blur_pipeline);
                    pass.set_bind_group(0, &blur_bg_h, &[]);
                    pass.draw(0..3, 0..1);
                }
                let blur_bg_v = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("frglib blur v"),
                    layout: &s.blur_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: s.blur_uniform_v.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(bloom_b) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&s.post_sampler) },
                    ],
                });
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("frglib blur v"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: bloom_a,
                            resolve_target: None,
                            depth_slice: None,
                            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                        })],
                        depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
                    });
                    pass.set_pipeline(&s.blur_pipeline);
                    pass.set_bind_group(0, &blur_bg_v, &[]);
                    pass.draw(0..3, 0..1);
                }
            }

            let bloom_intensity = settings.bloom.map(|b| b.intensity).unwrap_or(0.0);
            let post_uniform = PostUniform {
                params: [settings.exposure, bloom_intensity, if bloom_enabled { 1.0 } else { 0.0 }, settings.tonemap.as_f32()],
            };
            let s = self.postprocess_state.as_ref().unwrap();
            self.queue.write_buffer(&s.post_uniform, 0, bytemuck::bytes_of(&post_uniform));
            let post_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("frglib postprocess bg"),
                layout: &s.post_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: s.post_uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(scene_view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(if bloom_enabled { bloom_a } else { scene_view }) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&s.post_sampler) },
                ],
            });
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("frglib postprocess"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &*color,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
                });
                pass.set_pipeline(&s.post_pipeline);
                pass.set_bind_group(0, &post_bg, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        self.prev_view_proj = view_proj;
        self.has_prev_view_proj = true;
        self.commands.clear();
    }

    /// Indices of the queued draws in render order.
    ///
    /// Opaque draws keep their queue order; transparent ones go last and are
    /// sorted by distance from the camera, farthest first.
    fn draw_order(&self) -> Vec<usize> {
        let camera = self.camera.position;
        let mut order: Vec<usize> = (0..self.commands.len()).collect();

        order.sort_by(|&a, &b| {
            let first = &self.commands[a];
            let second = &self.commands[b];
            let first_transparent = first.material.is_transparent();
            let second_transparent = second.material.is_transparent();

            first_transparent.cmp(&second_transparent).then_with(|| {
                if first_transparent {
                    let first_distance = first.model.w_axis.truncate().distance_squared(camera);
                    let second_distance = second.model.w_axis.truncate().distance_squared(camera);

                    // Far to near: the farther draw comes first.
                    second_distance
                        .partial_cmp(&first_distance)
                        .unwrap_or(std::cmp::Ordering::Equal)
                } else {
                    std::cmp::Ordering::Equal
                }
            })
        });

        order
    }

    /// The pipeline one queued draw renders with.
    ///
    /// Lines keep their own pipelines; triangles go through
    /// [`triangle_pipeline`](Self::triangle_pipeline), which honours the
    /// wireframe toggle.
    fn pipeline_for(
        &self,
        material: Material,
        topology: wgpu::PrimitiveTopology,
        textured: bool,
    ) -> &wgpu::RenderPipeline {
        match (material, topology, textured) {
            (Material::Transparent, wgpu::PrimitiveTopology::LineList, _) => {
                &self.transparent_lines
            }
            (_, wgpu::PrimitiveTopology::LineList, _) => &self.unlit_lines,
            (_, wgpu::PrimitiveTopology::TriangleList, _) => {
                self.triangle_pipeline(material, textured)
            }
            _ => &self.unlit_triangles,
        }
    }

    /// The triangle pipeline for a material, in fill or line mode.
    fn triangle_pipeline(&self, material: Material, textured: bool) -> &wgpu::RenderPipeline {
        if self.wireframe {
            if let Some(wire) = &self.wireframe_pipelines {
                return match (material, textured) {
                    (Material::Lit, true) => &wire.lit_textured,
                    (Material::Lit, false) => &wire.lit,
                    (Material::Unlit, true) => &wire.unlit_textured,
                    (Material::Unlit, false) => &wire.unlit,
                    (Material::Transparent, true) => &wire.transparent_textured,
                    (Material::Transparent, false) => &wire.transparent,
                    (Material::Custom(id), true) => self.custom_pipelines[id as usize]
                        .wireframe_textured
                        .as_ref()
                        .unwrap_or(&self.unlit_textured),
                    (Material::Custom(id), false) => self.custom_pipelines[id as usize]
                        .wireframe_triangles
                        .as_ref()
                        .unwrap_or(&self.unlit_triangles),
                };
            }
        }

        match (material, textured) {
            (Material::Lit, true) => &self.lit_textured,
            (Material::Lit, false) => &self.lit_triangles,
            (Material::Unlit, true) => &self.unlit_textured,
            (Material::Unlit, false) => &self.unlit_triangles,
            (Material::Transparent, true) => &self.transparent_textured,
            (Material::Transparent, false) => &self.transparent_triangles,
            (Material::Custom(id), true) => &self.custom_pipelines[id as usize].textured,
            (Material::Custom(id), false) => &self.custom_pipelines[id as usize].triangles,
        }
    }

    fn queue_mesh(
        &mut self,
        mesh: &GpuMesh,
        model: Mat4,
        color: [f32; 4],
        material: Material,
        texture: Option<wgpu::BindGroup>,
    ) {
        self.queue_mesh_skinned(mesh, model, color, material, texture, None);
    }

    fn queue_mesh_skinned(
        &mut self,
        mesh: &GpuMesh,
        model: Mat4,
        color: [f32; 4],
        material: Material,
        texture: Option<wgpu::BindGroup>,
        joints: Option<Vec<Mat4>>,
    ) {
        if mesh.vertex_count == 0 {
            return;
        }

        self.commands.push(DrawCommand {
            mesh: mesh.clone(),
            model,
            color,
            material,
            texture,
            joints,
        });
    }

    fn texture_bind_group(&mut self, texture: &Texture) -> wgpu::BindGroup {
        if let Some(group) = self.texture_bind_groups.get(&texture.id()) {
            return group.clone();
        }

        let group = create_texture_bind_group(
            &self.device,
            &self.texture_layout,
            &self.sampler,
            texture.view(),
        );
        self.texture_bind_groups.insert(texture.id(), group.clone());
        group
    }

    fn grid_mesh(&mut self, slices: u32, spacing: f32) -> GpuMesh {
        let spacing_bits = spacing.to_bits();

        if let Some(cache) = &self.grid {
            if cache.slices == slices && cache.spacing_bits == spacing_bits {
                return cache.mesh.clone();
            }
        }

        let mesh = GpuMesh::upload(&self.device, &Mesh::grid(slices, spacing));
        self.grid = Some(GridCache {
            slices,
            spacing_bits,
            mesh: mesh.clone(),
        });
        mesh
    }

    fn ensure_motion_blur_state(&mut self) {
        if self.motion_blur_state.is_some() {
            return;
        }

        let shader = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("frglib motion blur shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("shaders/motion_blur.wgsl").into()),
            });

        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("frglib motion blur layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: NonZeroU64::new(
                                size_of::<MotionBlurUniform>() as u64
                            ),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            });

        let pipeline_layout =
            self.device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("frglib motion blur pipeline layout"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                });

        let pipeline = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("frglib motion blur pipeline"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    unclipped_depth: false,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: 1,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            });

        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("frglib motion blur sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..wgpu::SamplerDescriptor::default()
        });

        let uniform_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frglib motion blur uniform"),
            size: size_of::<MotionBlurUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        self.motion_blur_state = Some(MotionBlurState {
            pipeline,
            layout,
            sampler,
            uniform_buffer,
            bind_group: None,
            bind_group_size: (0, 0),
            scene_color: None,
            scene_size: (0, 0),
        });
    }

    fn ensure_postprocess_state(&mut self) {
        if self.postprocess_state.is_some() {
            return;
        }

        let make_fullscreen = |label: &str, wgsl: &str| {
            let shader = self
                .device
                .create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some(label),
                    source: wgpu::ShaderSource::Wgsl(wgsl.into()),
                });
            shader
        };

        let post_shader = make_fullscreen(
            "frglib postprocess shader",
            include_str!("shaders/postprocess.wgsl"),
        );
        let extract_shader = make_fullscreen(
            "frglib bloom extract shader",
            include_str!("shaders/bloom_extract.wgsl"),
        );
        let blur_shader = make_fullscreen("frglib blur shader", include_str!("shaders/blur.wgsl"));

        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("frglib postprocess sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..wgpu::SamplerDescriptor::default()
        });

        let post_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("frglib postprocess layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: NonZeroU64::new(size_of::<PostUniform>() as u64),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let post_pipeline = {
            let layout = self
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("frglib postprocess pipeline layout"),
                    bind_group_layouts: &[Some(&post_layout)],
                    immediate_size: 0,
                });
            self.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("frglib postprocess pipeline"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &post_shader,
                        entry_point: Some("vs_main"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &post_shader,
                        entry_point: Some("fs_main"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: self.format,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        ..wgpu::PrimitiveState::default()
                    },
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                })
        };

        let post_uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frglib postprocess uniform"),
            size: size_of::<PostUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let extract_layout =
            self.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("frglib bloom extract layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: NonZeroU64::new(
                                    size_of::<BloomExtractUniform>() as u64,
                                ),
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                    ],
                });
        let extract_pipeline = {
            let layout = self
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("frglib bloom extract pipeline layout"),
                    bind_group_layouts: &[Some(&extract_layout)],
                    immediate_size: 0,
                });
            self.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("frglib bloom extract pipeline"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &extract_shader,
                        entry_point: Some("vs_main"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &extract_shader,
                        entry_point: Some("fs_main"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: self.format,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        ..wgpu::PrimitiveState::default()
                    },
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                })
        };
        let extract_uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frglib bloom extract uniform"),
            size: size_of::<BloomExtractUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let blur_layout =
            self.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("frglib blur layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: NonZeroU64::new(size_of::<BlurUniform2>() as u64),
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                    ],
                });
        let blur_pipeline = {
            let layout = self
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("frglib blur pipeline layout"),
                    bind_group_layouts: &[Some(&blur_layout)],
                    immediate_size: 0,
                });
            self.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("frglib blur pipeline"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &blur_shader,
                        entry_point: Some("vs_main"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &blur_shader,
                        entry_point: Some("fs_main"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: self.format,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        ..wgpu::PrimitiveState::default()
                    },
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                })
        };
        let blur_uniform_h = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frglib blur uniform h"),
            size: size_of::<BlurUniform2>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let blur_uniform_v = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frglib blur uniform v"),
            size: size_of::<BlurUniform2>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        self.postprocess_state = Some(PostProcessState {
            post_pipeline,
            post_layout,
            post_uniform,
            post_sampler: sampler,
            extract_pipeline,
            extract_layout,
            extract_uniform,
            blur_pipeline,
            blur_layout,
            blur_uniform_h,
            blur_uniform_v,
            scene_color: None,
            compose_color: None,
            bloom_a: None,
            bloom_b: None,
            size: (0, 0),
            bloom_size: (0, 0),
        });
    }

    fn ensure_postprocess_targets(&mut self, size: (u32, u32)) {
        self.ensure_postprocess_state();
        let bloom_size = ((size.0 / 2).max(1), (size.1 / 2).max(1));

        let recreate = {
            let s = self.postprocess_state.as_ref().unwrap();
            s.size != size || s.scene_color.is_none() || s.compose_color.is_none()
        };
        if recreate {
            let make = |label: &str| {
                let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: size.0.max(1),
                        height: size.1.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: self.format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                texture.create_view(&wgpu::TextureViewDescriptor::default())
            };
            let scene = make("frglib scene color");
            let compose = make("frglib compose color");
            let s = self.postprocess_state.as_mut().unwrap();
            s.scene_color = Some(scene);
            s.compose_color = Some(compose);
            s.size = size;
        }

        let recreate_bloom = {
            let s = self.postprocess_state.as_ref().unwrap();
            s.bloom_size != bloom_size || s.bloom_a.is_none() || s.bloom_b.is_none()
        };
        if recreate_bloom {
            let make = |label: &str| {
                let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: bloom_size.0.max(1),
                        height: bloom_size.1.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: self.format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                texture.create_view(&wgpu::TextureViewDescriptor::default())
            };
            let a = make("frglib bloom a");
            let b = make("frglib bloom b");
            let s = self.postprocess_state.as_mut().unwrap();
            s.bloom_a = Some(a);
            s.bloom_b = Some(b);
            s.bloom_size = bloom_size;
        }
    }

    fn ensure_depth_blit_state(&mut self) {
        if self.depth_blit.is_some() { return; }

        let make = |multisampled: bool| -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
            let shader_src = if multisampled {
                r#"
@group(0) @binding(0) var depth_tex: texture_depth_multisampled_2d;
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
  var p = array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0), vec2<f32>(3.0,-1.0), vec2<f32>(-1.0,3.0));
  let q=p[i]; var o:VsOut; o.pos=vec4<f32>(q,0.0,1.0); o.uv=vec2<f32>(q.x*0.5+0.5, 1.0-(q.y*0.5+0.5)); return o;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let dims = textureDimensions(depth_tex);
  let coord = clamp(vec2<i32>(in.uv * vec2<f32>(f32(dims.x), f32(dims.y))), vec2<i32>(0), vec2<i32>(i32(dims.x)-1, i32(dims.y)-1));
  let d = textureLoad(depth_tex, coord, 0);
  return vec4<f32>(d, 0.0, 0.0, 1.0);
}
"#
            } else {
                r#"
@group(0) @binding(0) var depth_tex: texture_depth_2d;
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
  var p = array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0), vec2<f32>(3.0,-1.0), vec2<f32>(-1.0,3.0));
  let q=p[i]; var o:VsOut; o.pos=vec4<f32>(q,0.0,1.0); o.uv=vec2<f32>(q.x*0.5+0.5, 1.0-(q.y*0.5+0.5)); return o;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let dims = textureDimensions(depth_tex);
  let coord = clamp(vec2<i32>(in.uv * vec2<f32>(f32(dims.x), f32(dims.y))), vec2<i32>(0), vec2<i32>(i32(dims.x)-1, i32(dims.y)-1));
  let d = textureLoad(depth_tex, coord, 0);
  return vec4<f32>(d, 0.0, 0.0, 1.0);
}
"#
            };
            let shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("frglib depth blit shader"),
                source: wgpu::ShaderSource::Wgsl(shader_src.into()),
            });
            let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("frglib depth blit layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled,
                    },
                    count: None,
                }],
            });
            let pl = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("frglib depth blit pipeline layout"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
            let pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("frglib depth blit pipeline"),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_main"), compilation_options: wgpu::PipelineCompilationOptions::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::R32Float, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, ..Default::default() },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
            (layout, pipeline)
        };

        let (layout_single, pipeline_single) = make(false);
        let (layout_msaa, pipeline_msaa) = make(true);
        self.depth_blit = Some(DepthBlitState { pipeline_single, pipeline_msaa, layout_single, layout_msaa });
    }

    fn resolve_depth_to_sample(&mut self, encoder: &mut wgpu::CommandEncoder, depth: &wgpu::TextureView, depth_sample: &wgpu::TextureView, sample_count: u32) {
        self.ensure_depth_blit_state();
        let state = self.depth_blit.as_ref().unwrap();
        let (layout, pipeline) = if sample_count > 1 { (&state.layout_msaa, &state.pipeline_msaa) } else { (&state.layout_single, &state.pipeline_single) };
        let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frglib depth blit bind group"),
            layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(depth) }],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("frglib depth blit"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: depth_sample,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 }), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }

    fn ensure_motion_blur_targets(&mut self, size: (u32, u32), depth_view: &wgpu::TextureView) {
        self.ensure_motion_blur_state();

        let rebuild_scene = self
            .motion_blur_state
            .as_ref()
            .is_none_or(|s| s.scene_size != size || s.scene_color.is_none());

        if rebuild_scene {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("frglib motion blur scene color"),
                size: wgpu::Extent3d {
                    width: size.0.max(1),
                    height: size.1.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            if let Some(state) = &mut self.motion_blur_state {
                state.scene_color = Some(view);
                state.scene_size = size;
                state.bind_group = None;
            }
        }

        let rebuild_bind_group = self.motion_blur_state.as_ref().is_none_or(|s| {
            s.bind_group.is_none() || s.bind_group_size != size || s.scene_color.is_none()
        });

        if rebuild_bind_group {
            let state = self.motion_blur_state.as_mut().unwrap();
            let scene_view = state.scene_color.as_ref().unwrap();
            let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("frglib motion blur bind group"),
                layout: &state.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: state.uniform_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(scene_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&state.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(depth_view),
                    },
                ],
            });
            state.bind_group = Some(bind_group);
            state.bind_group_size = size;
        }
    }

    fn ensure_draw_capacity(&mut self, needed: u32) {
        if needed <= self.draw_capacity {
            return;
        }

        // Grow geometrically so a scene that slowly gains instances does not
        // rebuild the buffer every frame.
        let capacity = needed.max(self.draw_capacity.saturating_mul(2));

        // One identity slot plus one slot per possible skinned draw. The draw
        // bind group references both buffers, so it has to be rebuilt when
        // either one grows.
        let skin_needed = needed.saturating_add(1);
        let (skin_buffer, skin_capacity) = if skin_needed > self.skin_capacity {
            let skin_capacity = skin_needed.max(self.skin_capacity.saturating_mul(2));
            let buffer = create_skin_buffer(&self.device, skin_capacity);
            write_skin_slot(&self.queue, &buffer, 0, None);
            (buffer, skin_capacity)
        } else {
            (self.skin_buffer.clone(), self.skin_capacity)
        };

        let (buffer, bind_group) = create_draw_bindings(
            &self.device,
            &self.draw_layout,
            self.draw_stride,
            capacity,
            size_of::<DrawUniform>() as u64,
            &skin_buffer,
        );

        self.draw_buffer = buffer;
        self.draw_bind_group = bind_group;
        self.draw_capacity = capacity;
        self.skin_buffer = skin_buffer;
        self.skin_capacity = skin_capacity;
    }
}

#[allow(clippy::too_many_arguments)]
fn create_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    topology: wgpu::PrimitiveTopology,
    cull: Option<wgpu::Face>,
    depth_write: bool,
    fragment_entry: &str,
    polygon_mode: wgpu::PolygonMode,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("frglib 3d pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(Vertex::layout())],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: cull,
            unclipped_depth: false,
            polygon_mode,
            conservative: false,
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: super::DEPTH_FORMAT,
            depth_write_enabled: Some(depth_write),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: sample_count,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        multiview_mask: None,
        cache: None,
    })
}

fn create_skybox_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("frglib skybox pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_skybox"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_skybox"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            unclipped_depth: false,
            polygon_mode: wgpu::PolygonMode::Fill,
            conservative: false,
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: super::DEPTH_FORMAT,
            // The sky sits on the far plane and must not hide the scene.
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: sample_count,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        multiview_mask: None,
        cache: None,
    })
}

fn create_skybox_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("frglib skybox"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn create_texture_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("frglib 3d texture"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn create_draw_bindings(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    stride: u64,
    capacity: u32,
    binding_size: u64,
    skin_buffer: &wgpu::Buffer,
) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("frglib draw uniforms"),
        size: stride * capacity as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("frglib draw uniforms"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: NonZeroU64::new(binding_size),
                }),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: skin_buffer,
                    offset: 0,
                    size: NonZeroU64::new(SKIN_STRIDE),
                }),
            },
        ],
    });

    (buffer, bind_group)
}

fn create_skin_buffer(device: &wgpu::Device, capacity: u32) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("frglib skin matrices"),
        size: SKIN_STRIDE * capacity as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Builds one fixed-size slot: the joint matrices followed by identity for the
/// unused entries. Writing one slot per draw keeps the shader indexing simple.
fn skin_slot(matrices: Option<&[Mat4]>) -> Vec<[[f32; 4]; 4]> {
    let mut slot = vec![Mat4::IDENTITY.to_cols_array_2d(); MAX_JOINTS];
    if let Some(matrices) = matrices {
        for (target, matrix) in slot.iter_mut().zip(matrices.iter().take(MAX_JOINTS)) {
            *target = matrix.to_cols_array_2d();
        }
    }
    slot
}

fn write_skin_slot(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    slot: usize,
    matrices: Option<&[Mat4]>,
) {
    let data = skin_slot(matrices);
    queue.write_buffer(
        buffer,
        slot as u64 * SKIN_STRIDE,
        bytemuck::cast_slice(&data),
    );
}

fn align_up(value: u64, alignment: u64) -> u64 {
    let alignment = alignment.max(1);
    value.div_ceil(alignment) * alignment
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniforms_are_aligned_to_the_device_stride() {
        assert_eq!(align_up(80, 256), 256);
        assert_eq!(align_up(256, 256), 256);
        assert_eq!(align_up(257, 256), 512);
    }

    #[test]
    fn a_zero_alignment_still_moves_forward() {
        assert_eq!(align_up(80, 0), 80);
    }

    #[test]
    fn the_draw_uniform_is_the_size_the_shader_expects() {
        // mat4x4 (64) + vec4 (16).
        assert_eq!(size_of::<DrawUniform>(), 80);
    }

    #[test]
    fn the_camera_uniform_has_room_for_every_light_and_the_skybox() {
        // view_proj (64) + inv_view_proj (64) + camera vec4 (16) + ambient
        // vec4 (16) + count vec4 (16) + four light arrays of MAX_LIGHTS vec4s.
        assert_eq!(size_of::<CameraUniform>(), 176 + MAX_LIGHTS * 4 * 16);
    }

    #[test]
    fn a_skin_slot_has_one_matrix_per_shader_joint() {
        assert_eq!(SKIN_STRIDE, MAX_JOINTS as u64 * 64);

        let empty = skin_slot(None);
        assert_eq!(empty.len(), MAX_JOINTS);
        assert_eq!(empty[0], Mat4::IDENTITY.to_cols_array_2d());

        let expected = Mat4::from_translation(glam::Vec3::X).to_cols_array_2d();
        let filled = skin_slot(Some(&[Mat4::from_translation(glam::Vec3::X)]));
        assert_eq!(filled[0], expected);
        assert_eq!(filled[1], Mat4::IDENTITY.to_cols_array_2d());
    }
}
