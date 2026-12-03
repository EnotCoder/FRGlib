//! A minimal FRGLib window.
//!
//! Run with `cargo run`; close it with Escape or the window button.

use frglib::{Color, Event, FrameClock, Keycode, Window};

fn main() -> Result<(), frglib::Error> {
    let mut window = Window::builder("{{project-name}}")
        .size(800, 600)
        .resizable(true)
        .background(Color::BLACK)
        .build()?;

    let mut clock = FrameClock::new(60.0);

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

        // Clears the window to its background colour and presents the frame.
        window.frame()?;
        clock.tick();
    }
}
