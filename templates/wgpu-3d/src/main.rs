//! A rotating cube, a grid and an orbiting camera on `wgpu`.
//!
//! Run with `cargo run`; close with Escape or the window button.

use frglib::gpu::glam::{Mat4, Vec3};
use frglib::gpu::{Camera3D, Renderer3D, WgpuWindow};
use frglib::{Color, Event, FrameClock, Keycode};

fn main() -> Result<(), frglib::gpu::Error> {
    let mut window = WgpuWindow::builder("{{project-name}}")
        .size(900, 600)
        .background(Color::rgb(16, 18, 26))
        .build()?;

    let mut renderer = Renderer3D::new(window.gpu());
    let mut clock = FrameClock::new(60.0);
    let mut time = 0.0f32;

    loop {
        for event in window.poll()? {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),
                Event::KeyDown {
                    key: Keycode::Escape,
                    ..
                } => return Ok(()),
                _ => {}
            }
        }

        time += clock.dt();

        let Some(mut frame) = window.begin_frame()? else {
            clock.tick();
            continue;
        };

        // The camera slowly circles the cube. `orbit` takes the point to look
        // at, the distance, the yaw and the pitch in radians.
        let camera = Camera3D::orbit(Vec3::new(0.0, 1.0, 0.0), 6.5, time * 0.6, 0.35);

        renderer.begin(&camera);
        renderer.draw_grid(24, 1.0, Color::rgb(58, 68, 84));

        let cube = Mat4::from_translation(Vec3::new(0.0, 1.0, 0.0))
            * Mat4::from_rotation_y(time)
            * Mat4::from_scale(Vec3::splat(1.5));
        renderer.draw_cube_model(cube, Color::rgb(146, 197, 141));

        renderer.finish(&mut frame);
        window.present(frame)?;
        clock.tick();
    }
}
