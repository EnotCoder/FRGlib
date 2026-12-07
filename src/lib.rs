//! Rust bindings to SDL3.
//!
//! A window with a renderer, window and input events, a [`TileMap`] for laying
//! tiles out over a world, and a [`ParticleSystem`] for sparks, smoke and
//! bursts that can be drawn through either renderer.
//!
//! With the `wgpu` feature the crate also grows a second window flavour,
//! [`gpu::WgpuWindow`], where SDL3 still owns the window and input but `wgpu`
//! owns the swapchain and the drawing. The two do not mix in one window: a
//! [`Window`] draws through `SDL_Renderer`, a [`gpu::WgpuWindow`] draws through
//! [`gpu::Renderer3D`] and [`gpu::Renderer2D`]. The latter covers 2D shapes,
//! textures, interface widgets and text, so the GPU window is not limited to
//! 3D scenes.
//!
//! # Example
//!
//! ```no_run
//! use frglib::{Color, Event, Window};
//! use std::time::Duration;
//!
//! # fn main() -> Result<(), frglib::Error> {
//! let mut window = Window::builder("FRGLib")
//!     .size(800, 600)
//!     .background(Color::GREEN)
//!     .build()?;
//!
//! loop {
//!     for event in window.poll()? {
//!         match event {
//!             Event::Quit | Event::CloseRequested => return Ok(()),
//!             Event::Resized { width, height } => println!("now {width}x{height}"),
//!             _ => {}
//!         }
//!     }
//!
//!     window.frame()?;
//!     std::thread::sleep(Duration::from_millis(16));
//! }
//! # }
//! ```
//!
//! # Limitations
//!
//! [`Window`] is intentionally neither `Send` nor `Sync`: SDL requires a window
//! to be created and used on the thread that initialised SDL first, and `sdl3`
//! keeps its types `!Send` for the same reason. That is normally the main
//! thread. The renderer, like the window, can only be created on the main
//! thread, so [`Window::frame`] has to be called from there too.

pub mod event;
#[cfg(feature = "wgpu")]
pub mod gpu;
pub mod graphics;
pub mod math;
pub mod noise;
pub mod particles;
pub mod tilemap;
pub mod timing;
pub mod ui;
pub mod window;

pub use event::{Event, Keycode, Mod, MouseButton, MouseWheelDirection};
#[cfg(feature = "wgpu")]
pub use gpu::Error as GpuError;
#[cfg(feature = "wgpu")]
pub use gpu::{
    Camera3D, FontId, Frame, GltfAnimation, GltfAnimationChannel, GltfAnimationPlayer,
    GltfAnimationProperty, GltfError, GltfImage, GltfInstance, GltfInterpolation, GltfMaterial,
    GltfModel, GltfNode, GltfPrimitive, GltfSkin, Gpu, GpuGltfModel, GpuGltfPrimitive, GpuMesh,
    GpuTexture, Light, LightKind, Material, Mesh, MotionBlurSettings, ObjError,
    PostProcessSettings, BloomSettings, Renderer2D, Renderer3D, Skybox, TextAlign, TonemapMode,
    Vertex, WgpuWindow, WgpuWindowBuilder, MAX_JOINTS, MAX_LIGHTS, SKYBOX_FACES,
};
// `wgpu` and `cached-textures` each have a public `Texture`. When both are on,
// the GPU one is reachable as `frglib::gpu::Texture`; the root name belongs to
// the cached SDL handle, since that is the one `Window::upload` returns.
#[cfg(all(feature = "wgpu", not(feature = "cached-textures")))]
pub use gpu::Texture;
#[cfg(feature = "cached-textures")]
pub use graphics::Animation;
#[cfg(feature = "cached-textures")]
pub use graphics::Texture;
pub use graphics::{Camera, Color, Image, Object};
pub use math::{cos, lerp, sin, Ease, Lerp, Mat3, Rect, Vec2};
pub use noise::Perlin;
pub use particles::{Emitter, Particle, ParticleShape, ParticleSystem};
pub use tilemap::{MapError, TileMap};
pub use timing::FrameClock;
pub use ui::{Anchor, Button, ButtonState, Font, Slider, SliderState, Text};
pub use window::{Draw, Error, Window, WindowBuilder};
