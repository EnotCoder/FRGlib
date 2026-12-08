//! imust — карта от первого лица.
//!
//! Запуск: `cargo run --example 3d_games-imust --features wgpu`

mod camera;
mod collision;

use frglib::gpu::glam::{Mat4, Vec3};
use frglib::gpu::{
    BloomSettings, GltfModel, MotionBlurSettings, PostProcessSettings, Renderer3D, TonemapMode,
    WgpuWindow,
};
use frglib::math::deg_to_rad;
use frglib::{Color, Event, FrameClock, Keycode, MouseButton};

use camera::CameraLook;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut window = WgpuWindow::builder("Imust")
        .size(1280, 720)
        .background(Color::BLACK)
        .sample_count(4)
        .build()?;

    let mut renderer = Renderer3D::new(window.gpu());
    renderer.set_motion_blur(Some(MotionBlurSettings {
        strength: 0.8,
        samples: 8,
        max_velocity: 0.08,
    }));
    renderer.set_postprocess(Some(PostProcessSettings {
        exposure: 1.15,
        tonemap: TonemapMode::Aces,
        bloom: Some(BloomSettings {
            threshold: 0.75,
            intensity: 0.45,
            knee: 0.2,
        }),
    }));

    // Карта из GLB.
    let map = GltfModel::from_file("examples/3d_games/assets/imust/map.glb")?;
    let map_gpu = renderer.create_gltf(&map)?;

    let mut clock = FrameClock::new(60.0);

    let map_scale = 10.0_f32;
    let map_transform = Mat4::from_scale(Vec3::splat(map_scale));
    let walls = collision::collect_walls(&map, map_transform);
    let player_radius = 0.35;

    let mut pos = collision::resolve_move(
        Vec3::new(7.0, -0.2, 7.0),
        Vec3::new(7.0, -0.2, 7.0),
        &walls,
        player_radius,
    );

    let mut yaw: f32 = deg_to_rad(-90.0);
    let mut yaw_target: f32 = yaw;
    let mut look = CameraLook::new();
    let mut drag_start_y: Option<f32> = None;
    let mut dash_remaining: f32 = 0.0;

    loop {
        for event in window.poll()? {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),
                Event::KeyDown { key, repeat, .. } if !repeat => match key {
                    Keycode::Escape => return Ok(()),
                    Keycode::M => {
                        let next = if renderer.motion_blur().is_some() {
                            None
                        } else {
                            Some(MotionBlurSettings {
                                strength: 0.8,
                                samples: 8,
                                max_velocity: 0.08,
                            })
                        };
                        renderer.set_motion_blur(next);
                    }
                    Keycode::B => {
                        let current = renderer.postprocess().unwrap_or_default();
                        let next = if current.bloom.is_some() {
                            PostProcessSettings { bloom: None, ..current }
                        } else {
                            PostProcessSettings {
                                bloom: Some(BloomSettings::default()),
                                ..current
                            }
                        };
                        renderer.set_postprocess(Some(next));
                    }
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
                        let dy = y - start_y;
                        // Взмах вниз = плавный рывок вперёд.
                        if dy > 60.0 {
                            dash_remaining += 1.8;
                        }
                    }
                    look.end_drag();
                }
                Event::MouseMotion { x, y, .. } => {
                    if let Some((dx, _dy)) = look.on_mouse_motion(x, y) {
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
        let t = 1.0 - (-12.0 * dt).exp();
        yaw += (yaw_target - yaw) * t;

        // Плавный рывок вперёд (ease-out).
        if dash_remaining > 0.001 {
            let step = dash_remaining * (1.0 - (-10.0 * dt).exp());
            let forward = Vec3::new(yaw.cos(), 0.0, yaw.sin()).normalize_or_zero();
            let desired = pos + forward * step;
            pos = collision::resolve_move(pos, desired, &walls, player_radius);
            dash_remaining -= step;
        } else {
            dash_remaining = 0.0;
        }

        let camera = look.camera(pos, yaw);

        renderer.begin(&camera);
        renderer.clear_lights();
        renderer.set_ambient(Color::rgb(255, 255, 255));

        renderer.draw_gltf(&map_gpu, map_transform);

        renderer.finish(&mut frame);
        window.present(frame)?;
        clock.tick();
    }
}
