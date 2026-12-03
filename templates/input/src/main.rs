//! Keyboard and mouse input.
//!
//! WASD or the arrow keys move the square, the mouse moves the marker, Space
//! returns the square to the centre, and Escape quits.

use frglib::{Color, Event, FrameClock, Keycode, Object, Vec2, Window};

/// Movement speed in pixels per second.
const SPEED: f32 = 320.0;
/// Side of the player square, in pixels.
const PLAYER: f32 = 48.0;

fn main() -> Result<(), frglib::Error> {
    let mut window = Window::builder("{{project-name}}")
        .size(900, 600)
        .resizable(true)
        .background(Color::rgb(18, 20, 28))
        .build()?;

    let (width, height) = window.size();
    let start = Vec2::new(width as f32 * 0.5, height as f32 * 0.5);

    let mut player = start;
    let mut cursor = None;

    // Held keys rather than events: a key repeats while it is down, but
    // movement should continue smoothly between those repeats.
    let mut pressed: Vec<Keycode> = Vec::new();
    let mut clock = FrameClock::new(60.0);

    loop {
        let events = window.poll()?;

        for event in &events {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),
                Event::KeyDown {
                    key: Keycode::Escape,
                    ..
                } => return Ok(()),
                Event::KeyDown {
                    key: Keycode::Space,
                    ..
                } => player = start,
                Event::KeyDown { key, .. } => {
                    if !pressed.contains(key) {
                        pressed.push(*key);
                    }
                }
                Event::KeyUp { key, .. } => pressed.retain(|held| held != key),
                // Keys released while the window was unfocused never arrive,
                // so the set is cleared instead of leaving a stuck key behind.
                Event::FocusLost => pressed.clear(),
                Event::MouseMotion { x, y } => cursor = Some(Vec2::new(*x, *y)),
                _ => {}
            }
        }

        let held = |key| pressed.contains(&key);

        let mut direction = Vec2::ZERO;
        for (keys, step) in [
            ([Keycode::Left, Keycode::A], Vec2::new(-1.0, 0.0)),
            ([Keycode::Right, Keycode::D], Vec2::new(1.0, 0.0)),
            ([Keycode::Up, Keycode::W], Vec2::new(0.0, -1.0)),
            ([Keycode::Down, Keycode::S], Vec2::new(0.0, 1.0)),
        ] {
            if keys.iter().any(|&key| held(key)) {
                direction += step;
            }
        }

        // `normalized` keeps diagonals from being faster: adding two unit axes
        // gives a vector of length sqrt(2), not 1.
        let dt = clock.dt();
        player += direction.normalized() * SPEED * dt;

        let (width, height) = window.size();
        let half = PLAYER / 2.0;
        player.x = player.x.clamp(half, (width as f32 - half).max(half));
        player.y = player.y.clamp(half, (height as f32 - half).max(half));

        let body = Object::from_xywh(player.x, player.y, PLAYER, PLAYER);
        let outline = Object::from_xywh(player.x, player.y, PLAYER + 8.0, PLAYER + 8.0);

        window.frame_with(|d| {
            d.draw_object(&outline, Color::rgb(92, 146, 210))?;
            d.fill_object(&body, Color::rgb(235, 240, 250))?;

            if let Some(cursor) = cursor {
                let marker = Object::from_xywh(cursor.x, cursor.y, 10.0, 10.0);
                d.fill_object(&marker, Color::rgb(220, 60, 60))?;
            }

            Ok(())
        })?;

        clock.tick();
    }
}
