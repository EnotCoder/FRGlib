//! Particles: a fountain that follows the mouse and a burst on click.
//!
//! Move the mouse to move the fountain, press the left button for a burst,
//! Space for one in the centre, and R to clear both systems. Escape quits.

use std::f32::consts::FRAC_PI_2;

use frglib::{
    Color, Emitter, Event, FrameClock, Keycode, MouseButton, ParticleShape, ParticleSystem, Vec2,
    Window,
};

fn main() -> Result<(), frglib::Error> {
    let mut window = Window::builder("{{project-name}}")
        .size(900, 600)
        .background(Color::rgb(14, 16, 22))
        .build()?;

    let (width, height) = window.size();

    // A continuous fountain. `direction(-PI/2)` points up the screen, and the
    // spread opens that into a cone.
    let mut fountain = ParticleSystem::with_emitter(
        1200,
        Emitter::new()
            .rate(90.0)
            .at(Vec2::new(width as f32 * 0.5, height as f32 - 70.0))
            .direction(-FRAC_PI_2)
            .spread(0.7)
            .speed(180.0, 340.0)
            .lifetime(0.8, 1.7)
            .gravity(Vec2::new(0.0, 380.0))
            .drag(0.25)
            .size(4.0, 9.0)
            .end_scale(0.15)
            .colors(Color::rgba(255, 214, 130, 255), Color::rgba(232, 78, 60, 0))
            .shape(ParticleShape::Circle),
    );

    // `rate(0)` emits nothing on its own: the system only produces particles
    // when `emit_at` is called, which is what a one-shot burst needs.
    let mut burst = ParticleSystem::with_emitter(
        1500,
        Emitter::new()
            .rate(0.0)
            .speed(60.0, 280.0)
            .lifetime(0.5, 1.1)
            .gravity(Vec2::new(0.0, 160.0))
            .drag(0.5)
            .size(3.0, 7.0)
            .end_scale(0.0)
            .colors(
                Color::rgba(150, 226, 255, 255),
                Color::rgba(80, 100, 240, 0),
            )
            .shape(ParticleShape::Square),
    );

    let mut clock = FrameClock::new(60.0);

    loop {
        for event in window.poll()? {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),
                Event::KeyDown {
                    key: Keycode::Escape,
                    ..
                } => return Ok(()),
                Event::MouseMotion { x, y } => {
                    fountain.emitter_mut().origin = Vec2::new(x, y);
                }
                Event::MouseButtonDown {
                    button: MouseButton::Left,
                    x,
                    y,
                    ..
                } => {
                    burst.emit_at(120, Vec2::new(x, y));
                }
                Event::KeyDown {
                    key: Keycode::Space,
                    ..
                } => {
                    let (w, h) = window.size();
                    burst.emit_at(200, Vec2::new(w as f32 * 0.5, h as f32 * 0.5));
                }
                Event::KeyDown {
                    key: Keycode::R, ..
                } => {
                    fountain.clear();
                    burst.clear();
                }
                _ => {}
            }
        }

        // Particles integrate in real time, not in frames, so the motion stays
        // the same on a slower machine.
        let dt = clock.dt();
        fountain.update(dt);
        burst.update(dt);

        window.frame_with(|d| {
            fountain.draw(d)?;
            burst.draw(d)?;
            Ok(())
        })?;

        clock.tick();
    }
}
