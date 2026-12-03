//! A tile map with a camera that follows the player.
//!
//! WASD or the arrow keys walk across the map, Space returns to the centre,
//! and Escape quits. The map is larger than the window, so only the visible
//! cells are drawn and the camera stops at the map edges.

use frglib::{Camera, Color, Event, FrameClock, Keycode, Object, TileMap, Vec2, Window};

/// Side of one cell, in world units.
const TILE: f32 = 64.0;
/// Walking speed in world units per second.
const SPEED: f32 = 260.0;

/// The level, one character per cell. Every row must have the same length.
const MAP: &[&str] = &[
    "####################",
    "#..................#",
    "#..~~~~....====....#",
    "#..~~~~....====....#",
    "#..........====....#",
    "#....####..........#",
    "#....####..........#",
    "#..................#",
    "#======............#",
    "#======....~~~~....#",
    "#..........~~~~....#",
    "#..................#",
    "#..................#",
    "####################",
];

#[derive(Clone, Copy)]
enum Tile {
    Grass,
    Path,
    Water,
    Tree,
}

impl Tile {
    /// A colour per kind of tile. Grass gets a checkerboard shade so the grid
    /// stays readable without a sprite sheet.
    fn color(self, col: usize, row: usize) -> Color {
        match self {
            Tile::Grass if (col + row) % 2 == 0 => Color::rgb(64, 110, 74),
            Tile::Grass => Color::rgb(58, 102, 68),
            Tile::Path => Color::rgb(146, 126, 92),
            Tile::Water => Color::rgb(52, 96, 148),
            Tile::Tree => Color::rgb(36, 74, 52),
        }
    }
}

fn main() -> Result<(), frglib::Error> {
    let map = TileMap::from_ascii(MAP, TILE, |character| match character {
        '.' => Some(Tile::Grass),
        '=' => Some(Tile::Path),
        '~' => Some(Tile::Water),
        '#' => Some(Tile::Tree),
        _ => None,
    })
    .expect("the map only uses known characters");

    let mut window = Window::builder("{{project-name}}")
        .size(900, 600)
        .resizable(true)
        .background(Color::rgb(12, 14, 18))
        .build()?;

    let start = Vec2::new(map.width() * 0.5, map.height() * 0.5);
    let mut player = start;
    let mut camera = Camera::new(player);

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
                Event::FocusLost => pressed.clear(),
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

        let dt = clock.dt();
        player += direction.normalized() * SPEED * dt;

        // Keep the player inside the map, then point the camera at it. The map
        // clamps the camera in turn, so the view stops at the edges instead of
        // showing empty space past them.
        let half = TILE * 0.5;
        player.x = player.x.clamp(half, map.width() - half);
        player.y = player.y.clamp(half, map.height() - half);

        camera.position = player;
        map.clamp_camera(&mut camera, window.size());

        let body = Object::from_xywh(player.x, player.y, TILE * 0.55, TILE * 0.55);
        let outline = Object::from_xywh(player.x, player.y, TILE * 0.75, TILE * 0.75);

        window.frame_with(|d| {
            // The camera is set first: everything drawn after this goes
            // through it, and `visible` uses the same camera to cull cells.
            d.set_camera(camera);

            for (col, row, tile) in map.visible(camera, d.size()) {
                let rect = map.cell_rect(col, row);

                // A two-pixel inset leaves a thin grid line between cells
                // without needing a texture or a second drawing pass.
                let cell = Object::from_xywh(
                    rect.x + rect.w * 0.5,
                    rect.y + rect.h * 0.5,
                    rect.w - 2.0,
                    rect.h - 2.0,
                );

                d.fill_object(&cell, tile.color(col, row))?;
            }

            d.draw_object(&outline, Color::rgb(24, 26, 32))?;
            d.fill_object(&body, Color::rgb(235, 240, 250))?;

            Ok(())
        })?;

        clock.tick();
    }
}
