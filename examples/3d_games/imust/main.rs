//! imust — карта от первого лица.
//!
//! Запуск: `cargo run --example 3d_games-imust --features wgpu`
//!
//! Управление:
//! - ЛКМ (зажать и тянуть): влево/вправо — поворот, вниз — рывок вперёд
//! - M: motion blur вкл/выкл
//! - B: bloom вкл/выкл
//! - Esc: выход

mod camera;
mod collision;

use frglib::gpu::glam::{Mat4, Vec3};
use frglib::gpu::{
    BloomSettings, GltfModel, Light, MotionBlurSettings, PostProcessSettings, Renderer3D,
    TonemapMode, WgpuWindow,
};
use frglib::math::deg_to_rad;
use frglib::{Color, Event, FrameClock, Keycode, MouseButton};

use camera::CameraLook;

const WINDOW_W: u32 = 1280;
const WINDOW_H: u32 = 720;
const MAP_SCALE: f32 = 10.0;
const PLAYER_RADIUS: f32 = 0.35;
const START_POS: Vec3 = Vec3::new(7.0, -0.2, 7.0);
const START_YAW_DEG: f32 = -90.0;

const LOOK_SMOOTHNESS: f32 = 12.0;
const DASH_DISTANCE: f32 = 1.8;
const DASH_SMOOTHNESS: f32 = 10.0;
const SWIPE_THRESHOLD_PX: f32 = 60.0;

fn motion_blur_settings() -> MotionBlurSettings {
    MotionBlurSettings {
        strength: 0.8,
        samples: 8,
        max_velocity: 0.08,
    }
}

fn postprocess_settings(bloom_enabled: bool) -> PostProcessSettings {
    PostProcessSettings {
        exposure: 1.15,
        tonemap: TonemapMode::Aces,
        bloom: bloom_enabled.then_some(BloomSettings {
            threshold: 0.75,
            intensity: 0.45,
            knee: 0.2,
        }),
    }
}

fn toggle_motion_blur(renderer: &mut Renderer3D) {
    let next = renderer.motion_blur().is_none().then(motion_blur_settings);
    renderer.set_motion_blur(next);
}

fn toggle_bloom(renderer: &mut Renderer3D) {
    let current = renderer.postprocess().unwrap_or_default();
    let bloom_enabled = current.bloom.is_none();
    renderer.set_postprocess(Some(postprocess_settings(bloom_enabled)));
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut window = WgpuWindow::builder("Imust")
        .size(WINDOW_W, WINDOW_H)
        .background(Color::BLACK)
        .sample_count(4)
        .build()?;

    let mut renderer = Renderer3D::new(window.gpu());
    renderer.set_motion_blur(Some(motion_blur_settings()));
    renderer.set_postprocess(Some(postprocess_settings(true)));

    let map = GltfModel::from_file("examples/3d_games/assets/imust/map.glb")?;
    let map_gpu = renderer.create_gltf(&map)?;
    let map_transform = Mat4::from_scale(Vec3::splat(MAP_SCALE));
    let walls = collision::collect_walls(&map, map_transform);

    let mut pos = collision::resolve_move(START_POS, START_POS, &walls, PLAYER_RADIUS);
    let mut yaw = deg_to_rad(START_YAW_DEG);
    let mut yaw_target = yaw;
    let mut dash_remaining = 0.0;
    let mut drag_start_y: Option<f32> = None;
    let mut look = CameraLook::new();
    let mut clock = FrameClock::new(60.0);

    // Статичная лампа в стартовой комнате (локальный свет с затуханием).
    let lamp_pos = pos + Vec3::new(1.5, 2.4, -1.0);

    loop {
        for event in window.poll()? {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),

                Event::KeyDown { key, repeat, .. } if !repeat => match key {
                    Keycode::Escape => return Ok(()),
                    Keycode::M => toggle_motion_blur(&mut renderer),
                    Keycode::B => toggle_bloom(&mut renderer),
                    _ => {}
                },

                Event::MouseButtonDown {
                    button: MouseButton::Left,
                    x,
                    y,
                    ..
                } => {
                    look.begin_drag(x, y);
                    drag_start_y = Some(y);
                }

                Event::MouseButtonUp {
                    button: MouseButton::Left,
                    y,
                    ..
                } => {
                    if let Some(start_y) = drag_start_y.take() {
                        if y - start_y > SWIPE_THRESHOLD_PX {
                            dash_remaining += DASH_DISTANCE;
                        }
                    }
                    look.end_drag();
                }

                Event::MouseMotion { x, y, .. } => {
                    if let Some((dx, _)) = look.on_mouse_motion(x, y) {
                        yaw_target += dx * look.sensitivity;
                    }
                }

                Event::FocusLost => {
                    look.end_drag();
                    drag_start_y = None;
                }

                _ => {}
            }
        }

        let Some(mut frame) = window.begin_frame()? else {
            clock.tick();
            continue;
        };

        let dt = clock.dt();

        // Плавный поворот камеры.
        yaw += (yaw_target - yaw) * smooth_factor(LOOK_SMOOTHNESS, dt);

        // Плавный рывок вперёд (ease-out).
        if dash_remaining > 0.001 {
            let step = dash_remaining * smooth_factor(DASH_SMOOTHNESS, dt);
            let forward = Vec3::new(yaw.cos(), 0.0, yaw.sin());
            pos = collision::resolve_move(pos, pos + forward * step, &walls, PLAYER_RADIUS);
            dash_remaining -= step;
        } else {
            dash_remaining = 0.0;
        }

        let camera = look.camera(pos, yaw);

        renderer.begin(&camera);
        renderer.clear_lights();
        renderer.set_ambient(Color::rgb(120, 120, 120));

        // Статичный локальный точечный свет.
        renderer.add_light(
            Light::point(lamp_pos, Color::rgb(255, 230, 190))
                .with_range(6.5)
                .with_intensity(3.5),
        );

        renderer.draw_gltf(&map_gpu, map_transform);
        renderer.finish(&mut frame);

        window.present(frame)?;
        clock.tick();
    }
}

fn smooth_factor(speed: f32, dt: f32) -> f32 {
    1.0 - (-speed * dt).exp()
}
