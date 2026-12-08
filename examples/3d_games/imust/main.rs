//! imust — карта от первого лица с фонариком.
//!
//! Запуск: `cargo run --example 3d_games-imust --features wgpu`
//!
//! Управление:
//! - WASD: ходьба
//! - ЛКМ зажать и тянуть влево/вправо: поворот камеры по горизонтали
//! - F: включить/выключить фонарик
//! - M: motion blur вкл/выкл
//! - B: bloom вкл/выкл
//! - Esc: выйти

mod camera;

use frglib::gpu::glam::{Mat4, Vec3};
use frglib::gpu::{
    BloomSettings, GltfModel, Light, MotionBlurSettings, PostProcessSettings, Renderer3D,
    TonemapMode, WgpuWindow,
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

    let info = window.gpu().adapter_info();
    println!("{} ({:?} {})", info.name, info.backend, info.driver);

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

    let mut flashlight_on = true;
    let map_scale = 10.0_f32;

    // Стартовая позиция игрока (масштаб карты учтён).
    let mut pos = Vec3::new(7.0, -0.2, 7.0);
    let mut look = CameraLook::new(deg_to_rad(-90.0));

    let mut move_forward = false;
    let mut move_back = false;
    let mut move_left = false;
    let mut move_right = false;

    loop {
        for event in window.poll()? {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),
                Event::KeyDown { key, repeat, .. } => {
                    if !repeat {
                        match key {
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
                        }
                    }
                    match key {
                        Keycode::W => move_forward = true,
                        Keycode::S => move_back = true,
                        Keycode::A => move_left = true,
                        Keycode::D => move_right = true,
                        _ => {}
                    }
                }
                Event::KeyUp { key, .. } => match key {
                    Keycode::W => move_forward = false,
                    Keycode::S => move_back = false,
                    Keycode::A => move_left = false,
                    Keycode::D => move_right = false,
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
                Event::FocusLost => {
                    look.end_drag();
                    move_forward = false;
                    move_back = false;
                    move_left = false;
                    move_right = false;
                }
                _ => {}
            }
        }

        let Some(mut frame) = window.begin_frame()? else {
            clock.tick();
            continue;
        };

        let dt = clock.dt();
        let speed = 2.5 * map_scale * 0.15; // нормальная скорость по увеличенной карте
        let forward = Vec3::new(look.yaw.cos(), 0.0, look.yaw.sin()).normalize_or_zero();
        let right = Vec3::new(-look.yaw.sin(), 0.0, look.yaw.cos()).normalize_or_zero();
        let mut move_dir = Vec3::ZERO;
        if move_forward { move_dir += forward; }
        if move_back { move_dir -= forward; }
        if move_left { move_dir -= right; }
        if move_right { move_dir += right; }
        if move_dir.length_squared() > 0.0 {
            pos += move_dir.normalize() * speed * dt;
        }

        let camera = look.camera(pos);

        renderer.begin(&camera);
        renderer.clear_lights();

        // Тёмный эмбиент + фонарик от камеры.
        renderer.set_ambient(Color::rgb(255, 255, 255));
        if flashlight_on {
            let forward = (camera.target - camera.position).normalize_or_zero();
            renderer.add_light(
                Light::spot(camera.position, forward, Color::rgb(255, 245, 220))
                    .with_range(60.0)
                    .with_intensity(10.0)
                    .with_cone(0.35, 0.6),
            );
        }

        renderer.draw_gltf(&map_gpu, Mat4::from_scale(Vec3::splat(map_scale)));

        renderer.finish(&mut frame);
        window.present(frame)?;
        clock.tick();
    }
}
