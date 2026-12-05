//! A tiny clicker: click the crystal, buy upgrades, watch the number grow.
//!
//! Click the crystal to earn points, then spend them on click power and
//! automatic income. `Escape` quits. The whole game is screen-space 2D: no
//! camera, no textures, just shapes, text, buttons and a particle burst.

use frglib::{
    Anchor, Button, Color, Emitter, Event, Font, FrameClock, Keycode, MouseButton, Object,
    ParticleShape, ParticleSystem, Rect, Text, Vec2, Window,
};

const FONT: &[u8] = include_bytes!("../{{asset_dir}}/font.ttf");

const WIDTH: u32 = 960;
const HEIGHT: u32 = 600;
const CRYSTAL: Vec2 = Vec2::new(390.0, 330.0);
const CRYSTAL_RADIUS: f32 = 116.0;

struct Upgrade {
    level: u32,
    base_cost: f64,
    growth: f64,
}

impl Upgrade {
    fn new(base_cost: f64, growth: f64) -> Self {
        Upgrade {
            level: 0,
            base_cost,
            growth,
        }
    }

    fn cost(&self) -> f64 {
        self.base_cost * self.growth.powi(self.level as i32)
    }

    fn buy(&mut self) -> bool {
        self.level += 1;
        true
    }
}

struct Popup {
    at: Vec2,
    value: f64,
    age: f32,
}

fn main() -> Result<(), frglib::Error> {
    let font = Font::from_bytes(FONT.to_vec())?;

    let mut window = Window::builder("{{project-name}}")
        .size(WIDTH, HEIGHT)
        .resizable(false)
        .background(Color::rgb(13, 16, 26))
        .build()?;

    let mut click_upgrade = Upgrade::new(25.0, 2.0);
    let mut auto_upgrade = Upgrade::new(100.0, 3.0);
    let mut score = 0.0f64;
    let mut total_clicks = 0u64;
    let mut popups: Vec<Popup> = Vec::new();

    let mut sparks = ParticleSystem::with_emitter(
        512,
        Emitter::new()
            .speed(80.0, 260.0)
            .lifetime(0.3, 0.8)
            .size(3.0, 7.0)
            .gravity(Vec2::new(0.0, 420.0))
            .drag(0.8)
            .colors(Color::rgb(140, 210, 255), Color::rgba(70, 110, 255, 0))
            .shape(ParticleShape::Circle),
    );

    let mut click_button = Button::new(Rect::new(684.0, 214.0, 226.0, 70.0)).with_colors(
        Color::rgb(42, 54, 84),
        Color::rgb(74, 104, 164),
        Color::rgb(148, 112, 62),
    );
    let mut auto_button = Button::new(Rect::new(684.0, 310.0, 226.0, 70.0)).with_colors(
        Color::rgb(42, 54, 84),
        Color::rgb(74, 104, 164),
        Color::rgb(148, 112, 62),
    );

    let mut cursor = Vec2::new(WIDTH as f32 / 2.0, HEIGHT as f32 / 2.0);
    let mut clock = FrameClock::new(60.0);
    let mut time = 0.0f32;

    loop {
        let dt = clock.dt();
        time += dt;
        score += auto_upgrade.level as f64 * 0.5 * f64::from(dt);

        let events = window.poll()?;
        let mut clicks = Vec::new();

        for event in &events {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),
                Event::KeyDown {
                    key: Keycode::Escape,
                    ..
                } => return Ok(()),
                Event::MouseMotion { x, y } => cursor = Vec2::new(*x, *y),
                Event::MouseButtonUp {
                    button: MouseButton::Left,
                    x,
                    y,
                    ..
                } => clicks.push(Vec2::new(*x, *y)),
                Event::FocusLost => {}
                _ => {}
            }
        }

        let click_power = 1.0 + click_upgrade.level as f64;
        let click_cost = click_upgrade.cost();
        let auto_cost = auto_upgrade.cost();

        if click_button.update(&events) && score >= click_cost {
            score -= click_cost;
            click_upgrade.buy();
        }
        if auto_button.update(&events) && score >= auto_cost {
            score -= auto_cost;
            auto_upgrade.buy();
        }

        for at in clicks {
            // A click on a shop button belongs to the shop, not to the crystal.
            if click_button.rect().contains(at.x, at.y) || auto_button.rect().contains(at.x, at.y) {
                continue;
            }

            if (at - CRYSTAL).length() <= CRYSTAL_RADIUS {
                score += click_power;
                total_clicks += 1;
                sparks.emit_at(26, at);
                popups.push(Popup {
                    at: at + Vec2::new(0.0, -18.0),
                    value: click_power,
                    age: 0.0,
                });
            }
        }

        for popup in &mut popups {
            popup.age += dt;
            popup.at.y -= 48.0 * dt;
        }
        popups.retain(|popup| popup.age < 0.9);
        sparks.update(dt);

        window.frame_with(|d| {
            // Decorative panels behind the crystal and the shop.
            d.fill_object(
                &Object::from_xywh(CRYSTAL.x, CRYSTAL.y + 150.0, 420.0, 34.0),
                Color::rgb(22, 28, 44),
            )?;
            d.fill_object(
                &Object::from_xywh(798.0, 300.0, 262.0, 286.0),
                Color::rgb(22, 28, 44),
            )?;

            let hovered = (cursor - CRYSTAL).length() <= CRYSTAL_RADIUS;
            let pulse = 1.0 + (time * 3.2).sin() * 0.035;

            // Nested diamonds give the crystal a faceted look without a sprite.
            let layers = [
                (CRYSTAL_RADIUS * 1.22 * pulse, Color::rgba(56, 92, 180, 70)),
                (CRYSTAL_RADIUS * 1.02 * pulse, Color::rgb(72, 134, 220)),
                (CRYSTAL_RADIUS * 0.76 * pulse, Color::rgb(102, 190, 255)),
                (CRYSTAL_RADIUS * 0.46 * pulse, Color::rgb(210, 242, 255)),
            ];
            for (index, (size, color)) in layers.iter().enumerate() {
                let diamond = Object::from_xywh(CRYSTAL.x, CRYSTAL.y, size * 2.0, size * 2.0)
                    .with_rotation(45.0 + index as f32 * 9.0 + time * 12.0);
                d.fill_object(&diamond, *color)?;
            }

            if hovered {
                let outline = Object::from_xywh(
                    CRYSTAL.x,
                    CRYSTAL.y,
                    CRYSTAL_RADIUS * 2.2,
                    CRYSTAL_RADIUS * 2.2,
                )
                .with_rotation(45.0);
                d.draw_object(&outline, Color::rgb(230, 250, 255))?;
            }

            sparks.draw(d)?;

            for popup in &popups {
                let t = (popup.age / 0.9).clamp(0.0, 1.0);
                let alpha = ((1.0 - t) * 255.0) as u8;
                Text::new(&font, &format!("+{}", short(popup.value)), 26.0)
                    .color(Color::rgba(255, 232, 140, alpha))
                    .at(popup.at.x, popup.at.y)
                    .draw(d)?;
            }

            Text::new(&font, &short(score), 58.0)
                .color(Color::rgb(240, 246, 255))
                .at(WIDTH as f32 / 2.0, 26.0)
                .anchored(Anchor::Top)
                .draw(d)?;
            Text::new(
                &font,
                &format!(
                    "{} per second   ·   {} clicks",
                    short(auto_upgrade.level as f64 * 0.5),
                    total_clicks
                ),
                18.0,
            )
            .color(Color::rgb(150, 170, 205))
            .at(WIDTH as f32 / 2.0, 96.0)
            .anchored(Anchor::Top)
            .draw(d)?;

            Text::new(&font, "UPGRADES", 22.0)
                .color(Color::rgb(190, 205, 232))
                .at(797.0, 150.0)
                .anchored(Anchor::Top)
                .draw(d)?;

            let click_label = format!(
                "Click power +1\n{}\nlevel {}",
                short(click_cost),
                click_upgrade.level
            );
            let auto_label = format!(
                "Auto miner +0.5/s\n{}\nlevel {}",
                short(auto_cost),
                auto_upgrade.level
            );

            click_button.draw(
                d,
                &Text::new(&font, click_label, 18.0).color(if score >= click_cost {
                    Color::rgb(238, 244, 255)
                } else {
                    Color::rgb(120, 132, 158)
                }),
            )?;
            auto_button.draw(
                d,
                &Text::new(&font, auto_label, 18.0).color(if score >= auto_cost {
                    Color::rgb(238, 244, 255)
                } else {
                    Color::rgb(120, 132, 158)
                }),
            )?;

            Text::new(
                &font,
                "Click the crystal to earn points   ·   Esc quits",
                16.0,
            )
            .color(Color::rgb(132, 146, 176))
            .at(WIDTH as f32 / 2.0, HEIGHT as f32 - 30.0)
            .anchored(Anchor::Bottom)
            .draw(d)?;

            Ok(())
        })?;

        clock.tick();
    }
}

/// Short numbers for a clicker: `987`, `1.25K`, `3.40M`, `2.10B`.
fn short(value: f64) -> String {
    if value < 1_000.0 {
        format!("{value:.0}")
    } else if value < 1_000_000.0 {
        format!("{:.2}K", value / 1_000.0)
    } else if value < 1_000_000_000.0 {
        format!("{:.2}M", value / 1_000_000.0)
    } else {
        format!("{:.2}B", value / 1_000_000_000.0)
    }
}
