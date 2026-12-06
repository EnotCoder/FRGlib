//! Демка типов света: sun, point, spot, area (plane).
//!
//! Запуск: `cargo run --example wgpu-lights --features wgpu`
//!
//! Сцена: несколько кубов и пол. Источники света можно переключать клавишами:
//! 1 - sun, 2 - point, 3 - spot, 4 - area. Escape - выход.

use frglib::gpu::glam::{Mat4, Vec2, Vec3};
use frglib::gpu::{Camera3D, Light, Renderer3D, WgpuWindow};
use frglib::{Color, Event, FrameClock, Keycode};

fn main() -> Result<(), frglib::gpu::Error> {
    let mut window = WgpuWindow::builder("FRGLib lights")
        .size(1000, 700)
        .background(Color::rgb(10, 12, 18))
        .build()?;

    let info = window.gpu().adapter_info();
    println!("{} ({:?} {})", info.name, info.backend, info.driver);
    println!("1: sun, 2: point, 3: spot, 4: area, Esc: quit");

    let mut renderer = Renderer3D::new(window.gpu());
    let mut clock = FrameClock::new(60.0);
    let mut time = 0.0f32;

    let mut enable_sun = true;
    let mut enable_point = true;
    let mut enable_spot = true;
    let mut enable_area = true;

    loop {
        for event in window.poll()? {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),
                Event::KeyDown {
                    key: Keycode::Escape,
                    ..
                } => return Ok(()),
                Event::KeyDown {
                    key: Keycode::_1,
                    ..
                } => enable_sun = !enable_sun,
                Event::KeyDown {
                    key: Keycode::_2,
                    ..
                } => enable_point = !enable_point,
                Event::KeyDown {
                    key: Keycode::_3,
                    ..
                } => enable_spot = !enable_spot,
                Event::KeyDown {
                    key: Keycode::_4,
                    ..
                } => enable_area = !enable_area,
                _ => {}
            }
        }

        time += clock.dt();

        let Some(mut frame) = window.begin_frame()? else {
            clock.tick();
            continue;
        };

        let camera = Camera3D::orbit(Vec3::new(0.0, 1.0, 0.0), 8.0, 0.7 + time * 0.25, 0.45);

        renderer.begin(&camera);
        renderer.clear_lights();
        renderer.set_ambient(Color::rgb(18, 18, 24));

        // Sun: parallel warm light.
        if enable_sun {
            renderer.add_light(
                Light::sun(Vec3::new(-0.5, -1.0, -0.3), Color::rgb(255, 236, 210))
                    .with_intensity(0.9),
            );
        }

        // Point: moving colored light.
        let point_pos = Vec3::new(time.cos() * 2.5, 1.8, time.sin() * 2.5);
        if enable_point {
            renderer.add_light(
                Light::point(point_pos, Color::rgb(255, 90, 90))
                    .with_range(6.0)
                    .with_intensity(2.2),
            );
        }

        // Spot: cone pointing down onto the scene.
        let spot_pos = Vec3::new(-2.2, 4.0, 1.5);
        let spot_dir = (Vec3::new(0.0, 0.5, 0.0) - spot_pos).normalize();
        if enable_spot {
            renderer.add_light(
                Light::spot(spot_pos, spot_dir, Color::rgb(120, 180, 255))
                    .with_range(10.0)
                    .with_cone(18.0_f32.to_radians(), 30.0_f32.to_radians())
                    .with_intensity(3.0),
            );
        }

        // Area (plane): rectangular soft light above the right side.
        let area_pos = Vec3::new(2.3, 3.0, -0.5);
        let area_dir = Vec3::new(0.0, -1.0, 0.1).normalize();
        if enable_area {
            renderer.add_light(
                Light::area(area_pos, area_dir, Color::rgb(140, 255, 170))
                    .with_size(Vec2::new(2.2, 1.2))
                    .with_range(8.0)
                    .with_intensity(2.0),
            );
        }

        // Floor
        renderer.draw_cube(
            Vec3::new(0.0, -0.25, 0.0),
            Vec3::new(10.0, 0.5, 10.0),
            Color::rgb(120, 120, 130),
        );

        // Cubes
        let cubes = [
            (Vec3::new(-2.0, 0.75, -1.0), Color::rgb(210, 210, 220)),
            (Vec3::new(0.0, 0.75, 0.5), Color::rgb(210, 210, 220)),
            (Vec3::new(2.0, 0.75, -0.8), Color::rgb(210, 210, 220)),
            (Vec3::new(-0.8, 1.9, -0.2), Color::rgb(220, 200, 170)),
        ];
        for (pos, color) in cubes {
            let t = Mat4::from_translation(pos)
                * Mat4::from_rotation_y(time * 0.4 + pos.x)
                * Mat4::from_scale(Vec3::splat(1.1));
            renderer.draw_cube_model(t, color);
        }

        // Small markers for light sources (unlit).
        renderer.draw_cube_with(point_pos, Vec3::splat(0.15), frglib::gpu::Material::Unlit, Color::rgb(255, 90, 90));
        renderer.draw_cube_with(spot_pos, Vec3::splat(0.15), frglib::gpu::Material::Unlit, Color::rgb(120, 180, 255));
        // Area marker shows plane orientation/size roughly.
        let area_marker = Mat4::from_translation(area_pos)
            * Mat4::from_scale(Vec3::new(2.2, 0.03, 1.2));
        renderer.draw_cube_model_with(area_marker, frglib::gpu::Material::Unlit, Color::rgb(140, 255, 170));

        renderer.finish(&mut frame);
        window.present(frame)?;

        clock.tick();
    }
}
