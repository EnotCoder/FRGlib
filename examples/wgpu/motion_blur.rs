//! First-person motion blur demo (wgpu).
//!
//! Run: `cargo run --example wgpu-motion-blur --features wgpu`
//!
//! Controls:
//! - Click: capture mouse
//! - Mouse: look around
//! - W/A/S/D: move
//! - Space / Left Ctrl: up / down
//! - Shift: faster
//! - M: toggle motion blur
//! - Esc: release mouse / quit

use frglib::gpu::glam::{Mat4, Vec3};
use frglib::gpu::{Camera3D, MotionBlurSettings, Renderer3D, WgpuWindow};
use frglib::math::deg_to_rad;
use frglib::{Color, Event, FrameClock, Keycode, MouseButton};

struct Input {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    fast: bool,
}

impl Input {
    fn new() -> Self {
        Self {
            forward: false,
            back: false,
            left: false,
            right: false,
            up: false,
            down: false,
            fast: false,
        }
    }

    fn handle_key(&mut self, key: Keycode, down: bool) {
        match key {
            Keycode::W => self.forward = down,
            Keycode::S => self.back = down,
            Keycode::A => self.left = down,
            Keycode::D => self.right = down,
            Keycode::Space => self.up = down,
            Keycode::LCtrl => self.down = down,
            Keycode::LShift => self.fast = down,
            _ => {}
        }
    }
}

fn main() -> Result<(), frglib::gpu::Error> {
    let mut window = WgpuWindow::builder("FRGLib motion blur (FPS)")
        .size(1280, 720)
        .background(Color::rgb(135, 180, 235))
        .build()?;

    let info = window.gpu().adapter_info();
    println!("{} ({:?} {})", info.name, info.backend, info.driver);
    println!("Click to capture mouse. WASD move, mouse look, M toggle blur, Esc quit.");

    let mut renderer = Renderer3D::new(window.gpu());
    renderer.set_motion_blur(Some(MotionBlurSettings {
        strength: 1.0,
        samples: 10,
        max_velocity: 0.12,
    }));

    let mut clock = FrameClock::new(60.0);
    let mut input = Input::new();
    let mut captured = false;
    let mut total_time = 0.0f32;

    let mut pos = Vec3::new(0.0, 1.8, 6.0);
    let mut yaw: f32 = -90.0_f32.to_radians();
    let mut pitch: f32 = 0.0;

    loop {
        for event in window.poll()? {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),
                Event::KeyDown { key, repeat, .. } if !repeat => {
                    if key == Keycode::Escape {
                        if captured {
                            captured = false;
                            window.set_relative_mouse_mode(false)?;
                        } else {
                            return Ok(());
                        }
                    } else if key == Keycode::M {
                        let next = if renderer.motion_blur().is_some() {
                            None
                        } else {
                            Some(MotionBlurSettings::default())
                        };
                        renderer.set_motion_blur(next);
                        println!(
                            "Motion blur: {}",
                            if renderer.motion_blur().is_some() { "ON" } else { "OFF" }
                        );
                    } else {
                        input.handle_key(key, true);
                    }
                }
                Event::KeyDown { key, .. } => input.handle_key(key, true),
                Event::KeyUp { key, .. } => input.handle_key(key, false),
                Event::MouseButtonDown {
                    button: MouseButton::Left,
                    ..
                } => {
                    if !captured {
                        captured = true;
                        window.set_relative_mouse_mode(true)?;
                    }
                }
                Event::FocusLost => {
                    captured = false;
                    let _ = window.set_relative_mouse_mode(false);
                }
                _ => {}
            }
        }

        let dt = clock.dt();
        total_time += dt;

        if captured {
            let delta = window.relative_mouse()?;
            let sensitivity = 0.0025;
            yaw += delta.x * sensitivity;
            pitch -= delta.y * sensitivity;
            let limit = deg_to_rad(89.0);
            pitch = pitch.clamp(-limit, limit);
        } else {
            // Drain relative delta so it doesn't jump on capture.
            let _ = window.relative_mouse();
        }

        let forward = Vec3::new(yaw.cos(), 0.0, yaw.sin()).normalize();
        let right = forward.cross(Vec3::Y).normalize();
        let mut wish = Vec3::ZERO;
        if input.forward { wish += forward; }
        if input.back { wish -= forward; }
        if input.right { wish += right; }
        if input.left { wish -= right; }
        if input.up { wish += Vec3::Y; }
        if input.down { wish -= Vec3::Y; }
        if wish.length_squared() > 0.0 {
            wish = wish.normalize();
        }
        let speed = if input.fast { 10.0 } else { 4.5 };
        pos += wish * speed * dt;

        let Some(mut frame) = window.begin_frame()? else {
            clock.tick();
            continue;
        };

        let look_dir = Vec3::new(
            yaw.cos() * pitch.cos(),
            pitch.sin(),
            yaw.sin() * pitch.cos(),
        );
        let camera = Camera3D::perspective(75.0, 0.1, 300.0)
            .position(pos)
            .target(pos + look_dir);

        renderer.begin(&camera);
        renderer.draw_grid(40, 1.0, Color::rgb(90, 100, 110));

        // Floor
        renderer.draw_cube(Vec3::new(0.0, -0.5, 0.0), Vec3::new(80.0, 1.0, 80.0), Color::rgb(95, 110, 95));

        // Some pillars / boxes to feel motion blur while turning.
        let colors = [
            Color::rgb(220, 90, 90),
            Color::rgb(90, 180, 220),
            Color::rgb(230, 200, 90),
            Color::rgb(140, 220, 140),
            Color::rgb(200, 140, 230),
            Color::rgb(240, 150, 90),
        ];
        for i in 0..36 {
            let a = i as f32 * 0.55;
            let radius = 4.0 + (i % 6) as f32 * 2.2;
            let x = a.cos() * radius;
            let z = a.sin() * radius;
            let h = 1.0 + (i % 5) as f32 * 0.8;
            let color = colors[i % colors.len()];
            renderer.draw_cube(Vec3::new(x, h * 0.5, z), Vec3::new(0.8, h, 0.8), color);
        }

        // A few long walls for strong parallax.
        for i in 0..8 {
            let z = -18.0 + i as f32 * 5.0;
            renderer.draw_cube(Vec3::new(-14.0, 1.5, z), Vec3::new(0.5, 3.0, 2.5), Color::rgb(170, 170, 185));
            renderer.draw_cube(Vec3::new(14.0, 1.5, z), Vec3::new(0.5, 3.0, 2.5), Color::rgb(170, 170, 185));
        }

        // Central reference cube.
        let t = total_time;
        let bob = (t * 2.0).sin() * 0.2;
        renderer.draw_cube_model(
            Mat4::from_translation(Vec3::new(0.0, 1.2 + bob, 0.0))
                * Mat4::from_rotation_y(t)
                * Mat4::from_scale(Vec3::splat(1.2)),
            Color::rgb(250, 245, 235),
        );

        renderer.finish(&mut frame);
        window.present(frame)?;
        clock.tick();
    }
}
