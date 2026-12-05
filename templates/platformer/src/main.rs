//! A small 2D platformer: run, jump, collect coins and reach the flag.
//!
//! `A/D` or the arrow keys move, `Space`, `W` or `Up` jumps, `R` restarts and
//! `Escape` quits. The level is ASCII art, so it is easy to edit: `#` is solid
//! ground, `=` is a one-way platform, `o` is a coin, `P` is the spawn and `F`
//! is the goal.
//!
//! The camera follows the player and the map clamps it at the edges. Collisions
//! are ordinary axis-aligned boxes resolved one axis at a time, which is enough
//! for a compact template and is easy to extend.

use frglib::{
    Anchor, Camera, Color, Emitter, Event, Font, FrameClock, Keycode, Object, ParticleShape,
    ParticleSystem, Rect, Text, TileMap, Vec2, Window,
};

const FONT: &[u8] = include_bytes!("../{{asset_dir}}/font.ttf");

/// Side of one level cell, in world units.
const TILE: f32 = 48.0;
/// Half of the player's collision box.
const HALF_W: f32 = 16.0;
const HALF_H: f32 = 24.0;

const RUN_SPEED: f32 = 280.0;
const ACCELERATION: f32 = 2400.0;
const FRICTION: f32 = 3000.0;
const GRAVITY: f32 = 2100.0;
const JUMP_SPEED: f32 = 760.0;
const MAX_FALL_SPEED: f32 = 900.0;
const COYOTE_TIME: f32 = 0.12;
const JUMP_BUFFER: f32 = 0.12;

/// 48 columns by 16 rows. Every row must have exactly the same length.
const LEVEL: &[&str] = &[
    "################################################",
    "#..............................................#",
    "#......o.......................o...............#",
    "#..............................................#",
    "#..............................................#",
    "#..........................====................#",
    "#...........o..................................#",
    "#..........====..........o.....................#",
    "#..............................................#",
    "#..............====.............o..............#",
    "#..............................................#",
    "#....o.........................................#",
    "#..P......................F....................#",
    "################################################",
    "################################################",
    "################################################",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tile {
    Empty,
    Solid,
    Platform,
    Coin,
    Spawn,
    Goal,
}

struct Coin {
    at: Vec2,
    taken: bool,
}

struct Player {
    pos: Vec2,
    vel: Vec2,
    on_ground: bool,
    coyote: f32,
}

impl Player {
    fn new(at: Vec2) -> Self {
        Player {
            pos: at,
            vel: Vec2::ZERO,
            on_ground: false,
            coyote: 0.0,
        }
    }

    fn rect(&self) -> Rect {
        Rect::new(
            self.pos.x - HALF_W,
            self.pos.y - HALF_H,
            HALF_W * 2.0,
            HALF_H * 2.0,
        )
    }
}

fn main() -> Result<(), frglib::Error> {
    let font = Font::from_bytes(FONT.to_vec())?;

    let map = TileMap::from_ascii(LEVEL, TILE, |character| match character {
        '#' => Some(Tile::Solid),
        '=' => Some(Tile::Platform),
        'o' => Some(Tile::Coin),
        'P' => Some(Tile::Spawn),
        'F' => Some(Tile::Goal),
        '.' | ' ' => Some(Tile::Empty),
        _ => None,
    })
    .expect("the level only uses known characters");

    let mut spawn = Vec2::new(TILE * 1.5, TILE * 12.5);
    let mut coins = Vec::new();
    let mut goal = None;

    for row in 0..map.rows() {
        for col in 0..map.cols() {
            match map.get(col, row) {
                Some(Tile::Spawn) => spawn = map.cell_center(col, row),
                Some(Tile::Coin) => coins.push(Coin {
                    at: map.cell_center(col, row),
                    taken: false,
                }),
                Some(Tile::Goal) => goal = Some(map.cell_rect(col, row)),
                _ => {}
            }
        }
    }

    let goal = goal.expect("the level has a goal tile");
    let mut player = Player::new(spawn);
    let mut camera = Camera::new(spawn);

    // A small spark burst on every collected coin.
    let mut sparks = ParticleSystem::with_emitter(
        256,
        Emitter::new()
            .speed(60.0, 180.0)
            .lifetime(0.25, 0.6)
            .size(3.0, 6.0)
            .gravity(Vec2::new(0.0, 380.0))
            .colors(Color::rgb(255, 226, 120), Color::rgba(255, 150, 40, 0))
            .shape(ParticleShape::Square),
    );

    let mut window = Window::builder("{{project-name}}")
        .size(960, 540)
        .resizable(true)
        .background(Color::rgb(24, 30, 42))
        .build()?;

    let mut pressed: Vec<Keycode> = Vec::new();
    let mut clock = FrameClock::new(60.0);
    let mut jump_buffer = 0.0f32;
    let mut time = 0.0f32;
    let mut won = false;

    loop {
        let dt = clock.dt();
        time += dt;

        for event in window.poll()? {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),
                Event::KeyDown {
                    key: Keycode::Escape,
                    ..
                } => return Ok(()),
                Event::KeyDown {
                    key: Keycode::R,
                    repeat: false,
                    ..
                } => {
                    restart(&mut player, spawn, &mut coins, &mut sparks, &mut won);
                    jump_buffer = 0.0;
                }
                Event::KeyDown { key, repeat, .. } => {
                    if !repeat && matches!(key, Keycode::Space | Keycode::W | Keycode::Up) {
                        jump_buffer = JUMP_BUFFER;
                    }
                    if !pressed.contains(&key) {
                        pressed.push(key);
                    }
                }
                Event::KeyUp { key, .. } => pressed.retain(|held| held != &key),
                Event::FocusLost => {
                    pressed.clear();
                    jump_buffer = 0.0;
                }
                _ => {}
            }
        }

        if !won {
            let mut direction = 0.0f32;
            if pressed.contains(&Keycode::A) || pressed.contains(&Keycode::Left) {
                direction -= 1.0;
            }
            if pressed.contains(&Keycode::D) || pressed.contains(&Keycode::Right) {
                direction += 1.0;
            }

            let target = direction * RUN_SPEED;
            let acceleration = if direction == 0.0 {
                FRICTION
            } else {
                ACCELERATION
            };
            player.vel.x = approach(player.vel.x, target, acceleration * dt);

            // Jump buffering and coyote time make the controls forgiving:
            // pressing slightly early or slightly after leaving a ledge still
            // jumps.
            let was_grounded = player.on_ground;
            player.coyote = if was_grounded {
                COYOTE_TIME
            } else {
                (player.coyote - dt).max(0.0)
            };
            jump_buffer = (jump_buffer - dt).max(0.0);

            if jump_buffer > 0.0 && player.coyote > 0.0 {
                player.vel.y = -JUMP_SPEED;
                player.on_ground = false;
                player.coyote = 0.0;
                jump_buffer = 0.0;
            }

            player.vel.y = (player.vel.y + GRAVITY * dt).min(MAX_FALL_SPEED);

            move_x(&map, &mut player, dt);
            move_y(&map, &mut player, dt);

            player.pos.x = player.pos.x.clamp(HALF_W, map.width() - HALF_W);

            // Falling into a gap is not fatal: put the player back at the
            // spawn and keep the coins already collected.
            if player.pos.y > map.height() + TILE {
                player = Player::new(spawn);
            }

            let body = player.rect();
            for coin in &mut coins {
                if coin.taken {
                    continue;
                }

                let coin_rect = Rect::new(coin.at.x - 11.0, coin.at.y - 11.0, 22.0, 22.0);
                if body.overlaps(&coin_rect) {
                    coin.taken = true;
                    sparks.emit_at(18, coin.at);
                }
            }

            if body.overlaps(&goal) {
                won = true;
            }

            sparks.update(dt);
        }

        let collected = coins.iter().filter(|coin| coin.taken).count();
        let camera_target = Vec2::new(player.pos.x, player.pos.y - 32.0);
        // A light smoothing keeps the view from snapping when the player lands.
        let follow = 1.0 - (-7.0 * dt).exp();
        camera.position += (camera_target - camera.position) * follow;
        map.clamp_camera(&mut camera, window.size());

        let (width, height) = window.size();
        let score = Text::new(&font, &format!("Coins {collected}/{}", coins.len()), 24.0)
            .color(Color::rgb(238, 242, 250))
            .at(24.0, 20.0)
            .anchored(Anchor::TopLeft);
        let hint = Text::new(&font, "A/D move   Space jump   R restart   Esc quit", 16.0)
            .color(Color::rgb(140, 152, 180))
            .at(24.0, height as f32 - 32.0)
            .anchored(Anchor::TopLeft);
        let win_title = won.then(|| {
            Text::new(&font, "LEVEL CLEAR!", 54.0)
                .color(Color::rgb(255, 220, 110))
                .at(width as f32 / 2.0, height as f32 / 2.0 - 18.0)
        });
        let win_hint = won.then(|| {
            Text::new(&font, "Press R to play again", 20.0)
                .color(Color::rgb(220, 226, 240))
                .at(width as f32 / 2.0, height as f32 / 2.0 + 36.0)
        });

        window.frame_with(|d| {
            d.set_camera(camera);

            for (col, row, tile) in map.visible(camera, d.size()) {
                let Some(color) = tile_color(*tile, col, row) else {
                    continue;
                };

                let rect = map.cell_rect(col, row);
                let cell = Object::from_xywh(
                    rect.x + rect.w / 2.0,
                    rect.y + rect.h / 2.0,
                    rect.w - 2.0,
                    rect.h - 2.0,
                );
                d.fill_object(&cell, color)?;
            }

            // Flag: a pole and a bright pennant, drawn from the goal cell.
            let pole = Object::from_xywh(goal.x + 10.0, goal.y - 34.0, 6.0, TILE + 34.0);
            let flag = Object::from_xywh(goal.x + 16.0, goal.y - 30.0, 28.0, 17.0);
            d.fill_object(&pole, Color::rgb(205, 212, 226))?;
            d.fill_object(&flag, Color::rgb(242, 188, 66))?;

            for coin in &coins {
                if coin.taken {
                    continue;
                }

                let bob = (time * 4.0 + coin.at.x * 0.01).sin() * 3.0;
                let diamond = Object::from_xywh(coin.at.x, coin.at.y + bob, 22.0, 22.0)
                    .with_rotation(time * 120.0);
                d.fill_object(&diamond, Color::rgb(255, 204, 72))?;
                d.draw_object(&diamond, Color::rgb(255, 244, 190))?;
            }

            sparks.draw(d)?;

            let body = player.rect();
            let outline = Object::from_xywh(
                body.x + body.w / 2.0,
                body.y + body.h / 2.0,
                body.w + 6.0,
                body.h + 6.0,
            );
            d.draw_object(&outline, Color::rgb(110, 148, 196))?;
            d.fill_object(
                &Object::from_xywh(body.x + body.w / 2.0, body.y + body.h / 2.0, body.w, body.h),
                Color::rgb(240, 244, 252),
            )?;
            d.fill_object(
                &Object::from_xywh(player.pos.x + 6.0, player.pos.y - 6.0, 7.0, 7.0),
                Color::rgb(40, 52, 74),
            )?;

            score.draw(d)?;
            hint.draw(d)?;
            if let Some(title) = &win_title {
                title.draw(d)?;
            }
            if let Some(hint) = &win_hint {
                hint.draw(d)?;
            }

            Ok(())
        })?;

        clock.tick();
    }
}

fn restart(
    player: &mut Player,
    spawn: Vec2,
    coins: &mut [Coin],
    sparks: &mut ParticleSystem,
    won: &mut bool,
) {
    *player = Player::new(spawn);
    for coin in coins {
        coin.taken = false;
    }
    *won = false;
    sparks.clear();
}

/// Moves `current` towards `target` by at most `step`.
fn approach(current: f32, target: f32, step: f32) -> f32 {
    if current < target {
        (current + step).min(target)
    } else {
        (current - step).max(target)
    }
}

/// Cell range a rectangle overlaps, clamped to the map.
fn bounds(map: &TileMap<Tile>, rect: Rect) -> (usize, usize, usize, usize) {
    let cell = map.cell_size();
    let last_col = map.cols().saturating_sub(1);
    let last_row = map.rows().saturating_sub(1);

    let col0 = ((rect.x / cell).floor().max(0.0) as usize).min(last_col);
    let col1 = (((rect.x + rect.w) / cell).floor().max(0.0) as usize).min(last_col);
    let row0 = ((rect.y / cell).floor().max(0.0) as usize).min(last_row);
    let row1 = (((rect.y + rect.h) / cell).floor().max(0.0) as usize).min(last_row);

    (col0, col1, row0, row1)
}

/// Horizontal movement, resolved against solid cells. One-way platforms do not
/// block the sides.
fn move_x(map: &TileMap<Tile>, player: &mut Player, dt: f32) {
    player.pos.x += player.vel.x * dt;
    let rect = player.rect();
    let (col0, col1, row0, row1) = bounds(map, rect);
    let mut wall = None;

    for row in row0..=row1 {
        for col in col0..=col1 {
            if !matches!(map.get(col, row), Some(Tile::Solid)) {
                continue;
            }

            let cell = map.cell_rect(col, row);
            if player.vel.x > 0.0 {
                wall = Some(wall.map_or(cell.x, |value: f32| value.min(cell.x)));
            } else if player.vel.x < 0.0 {
                wall = Some(wall.map_or(cell.x + cell.w, |value: f32| value.max(cell.x + cell.w)));
            }
        }
    }

    if let Some(wall) = wall {
        if player.vel.x > 0.0 {
            player.pos.x = wall - HALF_W - 0.01;
        } else {
            player.pos.x = wall + HALF_W + 0.01;
        }
        player.vel.x = 0.0;
    }
}

/// Vertical movement. Solid cells stop the player from both sides; platforms
/// stop a fall only when the player was above them at the start of the step.
fn move_y(map: &TileMap<Tile>, player: &mut Player, dt: f32) {
    let previous_bottom = player.pos.y + HALF_H;
    player.pos.y += player.vel.y * dt;
    player.on_ground = false;

    let rect = player.rect();
    let (col0, col1, row0, row1) = bounds(map, rect);
    let mut land = None;
    let mut ceiling = None;

    for row in row0..=row1 {
        for col in col0..=col1 {
            let Some(tile) = map.get(col, row) else {
                continue;
            };
            let cell = map.cell_rect(col, row);

            match tile {
                Tile::Solid if player.vel.y > 0.0 => {
                    land = Some(land.map_or(cell.y, |value: f32| value.min(cell.y)));
                }
                Tile::Solid if player.vel.y < 0.0 => {
                    ceiling = Some(
                        ceiling.map_or(cell.y + cell.h, |value: f32| value.max(cell.y + cell.h)),
                    );
                }
                Tile::Platform if player.vel.y > 0.0 && previous_bottom <= cell.y + 1.0 => {
                    land = Some(land.map_or(cell.y, |value: f32| value.min(cell.y)));
                }
                _ => {}
            }
        }
    }

    if let Some(top) = land {
        player.pos.y = top - HALF_H - 0.01;
        player.vel.y = 0.0;
        player.on_ground = true;
        player.coyote = COYOTE_TIME;
    } else if let Some(bottom) = ceiling {
        player.pos.y = bottom + HALF_H + 0.01;
        player.vel.y = 0.0;
    }
}

fn tile_color(tile: Tile, col: usize, row: usize) -> Option<Color> {
    match tile {
        Tile::Solid if (col + row) % 2 == 0 => Some(Color::rgb(52, 92, 72)),
        Tile::Solid => Some(Color::rgb(46, 82, 64)),
        Tile::Platform => Some(Color::rgb(142, 110, 70)),
        _ => None,
    }
}
