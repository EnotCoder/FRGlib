//! Drawing primitives with `frame_with`.
//!
//! The square follows the window size, so resizing keeps it centred and
//! proportional. Run with `cargo run`; close with Escape.

use frglib::{Color, Event, FrameClock, Keycode, Object, Window};

fn main() -> Result<(), frglib::Error> {
    let mut window = Window::builder("{{project-name}}")
        .size(800, 600)
        .resizable(true)
        .background(Color::BLACK)
        .build()?;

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

        let (width, height) = window.size();
        let (centre_x, centre_y) = (width as f32 / 2.0, height as f32 / 2.0);
        let side = (width.min(height) as f32 * 0.35).max(40.0);

        // Two squares turning in opposite directions. `Object` rotates around
        // its position, which is the centre, in degrees.
        let outline = Object::from_xywh(centre_x, centre_y, side * 1.4, side * 1.4)
            .with_rotation(time * 20.0);
        let square =
            Object::from_xywh(centre_x, centre_y, side, side).with_rotation(-time * 45.0);

        window.frame_with(|d| {
            d.draw_object(&outline, Color::rgb(70, 82, 110))?;
            d.fill_object(&square, Color::rgb(220, 60, 60))?;
            Ok(())
        })?;

        clock.tick();
    }
}
