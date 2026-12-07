//! imust — тёмная комната от первого лица с фонариком.
//!
//! Запуск: `cargo run --example 3d_games-imust --features wgpu`
//!
//! Управление:
//! - ЛКМ зажать и тянуть влево/вправо: поворот камеры по горизонтали
//! - F: включить/выключить фонарик
//! - Esc: выйти

mod camera;
mod world;

use frglib::gpu::glam::Vec3;
use frglib::gpu::{
    BloomSettings, Light, MotionBlurSettings, PostProcessSettings, Renderer3D, TonemapMode,
    WgpuWindow,
};
use frglib::math::deg_to_rad;
use frglib::{Color, Event, FrameClock, Keycode, MouseButton};

use camera::CameraLook;

fn main() -> Result<(), frglib::gpu::Error> {
    let mut window = WgpuWindow::builder("imust")
        .size(1280, 720)
        .background(Color::rgb(2, 2, 4))
        .sample_count(4)
        .build()?;

    let info = window.gpu().adapter_info();
    println!("{} ({:?} {})", info.name, info.backend, info.driver);
    println!("Hold LMB and drag left/right to look. F flashlight, M motion blur, B bloom, Esc quit. (No WASD movement)");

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

    let mut clock = FrameClock::new(60.0);

    let mut flashlight_on = true;

    // Fixed player position (no walking).
    let pos = Vec3::new(0.0, 1.7, 0.0);
    let mut look = CameraLook::new(deg_to_rad(-90.0));

    loop {
        for event in window.poll()? {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),
                Event::KeyDown { key, repeat, .. } if !repeat => match key {
                    Keycode::Escape => return Ok(()),
                    Keycode::F => {
                        flashlight_on = !flashlight_on;
                        println!("Flashlight: {}", if flashlight_on { "ON" } else { "OFF" });
                    }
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
                        println!("Motion blur: {}", if renderer.motion_blur().is_some() { "ON" } else { "OFF" });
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
                        println!("Bloom: {}", if next.bloom.is_some() { "ON" } else { "OFF" });
                    }
                    _ => {}
                },
                Event::MouseButtonDown {
                    button: MouseButton::Left,
                    x,
                    ..
                } => look.begin_drag(x),
                Event::MouseButtonUp {
                    button: MouseButton::Left,
                    ..
                } => look.end_drag(),
                Event::MouseMotion { x, .. } => look.on_mouse_motion(x),
                Event::FocusLost => look.end_drag(),
                _ => {}
            }
        }

        let Some(mut frame) = window.begin_frame()? else {
            clock.tick();
            continue;
        };

        let camera = look.camera(pos);
        let look_dir = (camera.target - camera.position).normalize_or_zero();

        renderer.begin(&camera);
        renderer.clear_lights();

        // Very dark ambient so the room is barely visible without flashlight.
        renderer.set_ambient(Color::rgb(4, 4, 6));

        if flashlight_on {
            // Flashlight attached to player/camera.
            let light_pos = pos + Vec3::new(0.0, -0.1, 0.0);
            renderer.add_light(
                Light::spot(light_pos, look_dir, Color::rgb(255, 244, 220))
                    .with_range(18.0)
                    .with_cone(deg_to_rad(12.0), deg_to_rad(28.0))
                    .with_intensity(8.0),
            );
            // Small fill near player so nearby geometry isn't pure black.
            renderer.add_light(
                Light::point(pos, Color::rgb(120, 130, 150))
                    .with_range(3.0)
                    .with_intensity(0.4),
            );
        }

        world::draw_room(&mut renderer);

        renderer.finish(&mut frame);
        window.present(frame)?;
        clock.tick();
    }
}
