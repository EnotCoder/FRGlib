//! A first-person target range on `wgpu`.
//!
//! `WASD` moves, `Shift` sprints, the right mouse button turns the view, the
//! left mouse button shoots and `R` resets the range. `Escape` quits. Targets
//! are cubes hit through a small sphere collider, so the crosshair is the only
//! aiming aid needed.
//!
//! SDL does not capture the cursor here, so looking around uses a drag. The
//! camera itself is an ordinary [`Camera3D`], and the HUD is `Renderer2D` drawn
//! over the 3D frame.

use frglib::gpu::glam::{Vec2 as GVec2, Vec3};
use frglib::gpu::{Camera3D, Light, Renderer2D, Renderer3D, WgpuWindow};
use frglib::{Color, Event, FrameClock, Keycode, MouseButton, Vec2};

const FONT: &[u8] = include_bytes!("../{{asset_dir}}/font.ttf");

const EYE_HEIGHT: f32 = 1.7;
const WALK_SPEED: f32 = 6.0;
const SPRINT_SPEED: f32 = 10.0;
const ARENA: f32 = 24.0;
const MOUSE_SENSITIVITY: f32 = 0.0035;
const TARGET_RADIUS: f32 = 0.92;
const WEAPON_COOLDOWN: f32 = 0.16;

struct Player {
    position: Vec3,
    yaw: f32,
    pitch: f32,
    pressed: Vec<Keycode>,
    dragging: bool,
    last_mouse: Vec2,
}

impl Player {
    fn new() -> Self {
        Player {
            position: Vec3::new(0.0, EYE_HEIGHT, 18.0),
            yaw: 0.0,
            pitch: 0.0,
            pressed: Vec::new(),
            dragging: false,
            last_mouse: Vec2::ZERO,
        }
    }

    fn look(&self) -> Vec3 {
        Vec3::new(
            self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            -self.yaw.cos() * self.pitch.cos(),
        )
    }

    fn camera(&self) -> Camera3D {
        Camera3D::perspective(70.0, 0.1, 200.0)
            .position(self.position)
            .target(self.position + self.look())
    }

    fn handle(&mut self, event: &Event) {
        match event {
            Event::KeyDown { key, .. } => {
                if !self.pressed.contains(key) {
                    self.pressed.push(*key);
                }
            }
            Event::KeyUp { key, .. } => self.pressed.retain(|held| held != key),
            Event::FocusLost => {
                self.pressed.clear();
                self.dragging = false;
            }
            Event::MouseMotion { x, y } => {
                let at = Vec2::new(*x, *y);
                if self.dragging {
                    let delta = at - self.last_mouse;
                    self.yaw += delta.x * MOUSE_SENSITIVITY;
                    self.pitch = (self.pitch - delta.y * MOUSE_SENSITIVITY).clamp(-1.45, 1.45);
                }
                self.last_mouse = at;
            }
            Event::MouseButtonDown {
                button: MouseButton::Right,
                x,
                y,
                ..
            } => {
                self.dragging = true;
                self.last_mouse = Vec2::new(*x, *y);
            }
            Event::MouseButtonUp {
                button: MouseButton::Right,
                ..
            } => self.dragging = false,
            _ => {}
        }
    }

    fn update(&mut self, dt: f32) {
        let held = |key| self.pressed.contains(&key);

        if held(Keycode::Left) {
            self.yaw += 1.8 * dt;
        }
        if held(Keycode::Right) {
            self.yaw -= 1.8 * dt;
        }
        if held(Keycode::Up) {
            self.pitch = (self.pitch + 1.3 * dt).clamp(-1.45, 1.45);
        }
        if held(Keycode::Down) {
            self.pitch = (self.pitch - 1.3 * dt).clamp(-1.45, 1.45);
        }

        let forward = Vec3::new(self.yaw.sin(), 0.0, -self.yaw.cos());
        let right = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin());

        let mut direction = Vec3::ZERO;
        if held(Keycode::W) {
            direction += forward;
        }
        if held(Keycode::S) {
            direction -= forward;
        }
        if held(Keycode::D) {
            direction += right;
        }
        if held(Keycode::A) {
            direction -= right;
        }

        if direction.length_squared() > 0.0 {
            let speed = if held(Keycode::LShift) || held(Keycode::RShift) {
                SPRINT_SPEED
            } else {
                WALK_SPEED
            };
            self.position += direction.normalize() * speed * dt;
        }

        let edge = ARENA - 1.5;
        self.position.x = self.position.x.clamp(-edge, edge);
        self.position.z = self.position.z.clamp(-edge, edge);
        self.position.y = EYE_HEIGHT;
    }
}

struct Target {
    position: Vec3,
    alive: bool,
    respawn: f32,
}

impl Target {
    fn new(x: f32, z: f32) -> Self {
        Target {
            position: Vec3::new(x, 1.25, z),
            alive: true,
            respawn: 0.0,
        }
    }
}

fn main() -> Result<(), frglib::gpu::Error> {
    let mut window = WgpuWindow::builder("{{project-name}}")
        .size(1100, 700)
        .background(Color::rgb(18, 24, 38))
        .build()?;

    let mut scene = Renderer3D::new(window.gpu());
    let mut ui = Renderer2D::new(window.gpu());
    let font = ui.load_font(FONT.to_vec())?;

    scene.set_lights([
        Light::directional(Vec3::new(-0.4, -0.8, -0.25), Color::rgb(255, 244, 218)),
        Light::point(Vec3::new(0.0, 7.0, 0.0), Color::rgb(110, 154, 255)).with_range(32.0),
    ]);
    scene.set_ambient(Color::rgb(46, 54, 72));

    let mut player = Player::new();
    let mut targets = initial_targets();
    let mut score = 0u32;
    let mut hits = 0u32;
    let mut shots = 0u32;
    let mut cooldown = 0.0f32;
    let mut tracer: Option<(Vec3, Vec3, f32)> = None;
    let mut clock = FrameClock::new(60.0);

    loop {
        let events = window.poll()?;
        let mut fire = false;
        let mut reset = false;

        for event in &events {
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
                } => reset = true,
                Event::MouseButtonDown {
                    button: MouseButton::Left,
                    ..
                } => fire = true,
                _ => {}
            }

            player.handle(event);
        }

        if reset {
            player = Player::new();
            targets = initial_targets();
            score = 0;
            hits = 0;
            shots = 0;
            cooldown = 0.0;
            tracer = None;
        }

        // A slow frame should not let the player cross a whole room in one
        // step; the same clamp the 3D examples use.
        let dt = clock.dt().min(0.05);
        player.update(dt);
        cooldown = (cooldown - dt).max(0.0);

        for target in &mut targets {
            if !target.alive {
                target.respawn -= dt;
                if target.respawn <= 0.0 {
                    target.alive = true;
                }
            }
        }

        if fire && cooldown <= 0.0 {
            cooldown = WEAPON_COOLDOWN;
            shots += 1;

            let origin = player.position;
            let direction = player.look();
            let mut nearest = None;

            for (index, target) in targets.iter().enumerate() {
                if !target.alive {
                    continue;
                }

                if let Some(distance) =
                    ray_sphere(origin, direction, target.position, TARGET_RADIUS)
                {
                    if nearest.map_or(true, |(_, closest)| distance < closest) {
                        nearest = Some((index, distance));
                    }
                }
            }

            if let Some((index, distance)) = nearest {
                targets[index].alive = false;
                targets[index].respawn = 1.8;
                hits += 1;
                score += 1;
                tracer = Some((
                    origin + direction * 0.5,
                    origin + direction * distance,
                    0.09,
                ));
            } else {
                tracer = Some((origin + direction * 0.5, origin + direction * 70.0, 0.05));
            }
        }

        if let Some((_, _, life)) = &mut tracer {
            *life -= dt;
        }
        if tracer.map_or(false, |(_, _, life)| life <= 0.0) {
            tracer = None;
        }

        let Some(mut frame) = window.begin_frame()? else {
            clock.tick();
            continue;
        };

        let camera = player.camera();
        scene.begin(&camera);
        draw_arena(&mut scene);

        for target in &targets {
            if !target.alive {
                continue;
            }

            scene.draw_cube(target.position, Vec3::splat(1.15), Color::rgb(224, 86, 72));
            scene.draw_sphere(target.position, TARGET_RADIUS, Color::rgb(255, 210, 140));
        }

        if let Some((from, to, _)) = tracer {
            scene.draw_line(from, to, Color::rgb(255, 236, 150));
        }

        scene.finish(&mut frame);

        ui.begin_overlay(&frame);
        let (width, height) = frame.size;
        let center = Vec2::new(width as f32 / 2.0, height as f32 / 2.0);

        // Crosshair: four small strokes around the centre.
        for (dx, dy) in [(-14.0, 0.0), (14.0, 0.0), (0.0, -14.0), (0.0, 14.0)] {
            let from = center + Vec2::new(dx, dy);
            let to = center + Vec2::new(dx * 0.35, dy * 0.35);
            ui.draw_line(from, to, 2.0, Color::rgba(245, 250, 255, 220));
        }
        ui.fill_circle(center, 2.0, Color::rgba(245, 250, 255, 220));

        ui.draw_text(
            font,
            &format!("Score: {score}    Hits: {hits}/{shots}"),
            24.0,
            20.0,
            26.0,
            Color::rgb(240, 245, 252),
        )?;
        ui.draw_text(
            font,
            "WASD move  ·  Shift sprint  ·  RMB look  ·  LMB shoot  ·  R reset  ·  Esc quit",
            24.0,
            height as f32 - 34.0,
            16.0,
            Color::rgb(168, 182, 210),
        )?;
        ui.finish(&mut frame);

        window.present(frame)?;
        clock.tick();
    }
}

fn initial_targets() -> Vec<Target> {
    [
        (-9.0, -4.0),
        (0.0, -10.0),
        (9.0, -3.0),
        (-15.0, 4.0),
        (14.0, 7.0),
        (0.0, -18.0),
    ]
    .into_iter()
    .map(|(x, z)| Target::new(x, z))
    .collect()
}

fn draw_arena(scene: &mut Renderer3D) {
    scene.draw_plane(
        Vec3::ZERO,
        GVec2::new(ARENA * 2.0, ARENA * 2.0),
        Color::rgb(34, 41, 56),
    );
    scene.draw_grid(48, 1.0, Color::rgb(58, 70, 92));

    let wall = Color::rgb(52, 64, 86);
    for (center, size) in [
        (
            Vec3::new(0.0, 1.5, -ARENA),
            Vec3::new(ARENA * 2.0, 3.0, 0.5),
        ),
        (Vec3::new(0.0, 1.5, ARENA), Vec3::new(ARENA * 2.0, 3.0, 0.5)),
        (
            Vec3::new(-ARENA, 1.5, 0.0),
            Vec3::new(0.5, 3.0, ARENA * 2.0),
        ),
        (Vec3::new(ARENA, 1.5, 0.0), Vec3::new(0.5, 3.0, ARENA * 2.0)),
    ] {
        scene.draw_cube(center, size, wall);
    }

    // A few crates break up the empty floor and give the eye something to
    // judge distance against.
    for (x, z, side) in [
        (-4.0, 2.0, 1.4),
        (5.0, 6.0, 1.8),
        (-12.0, -12.0, 2.2),
        (13.0, -14.0, 1.6),
        (18.0, 0.0, 1.2),
    ] {
        scene.draw_cube(
            Vec3::new(x, side * 0.5, z),
            Vec3::splat(side),
            Color::rgb(126, 104, 78),
        );
    }
}

/// Distance along `direction` to a sphere, or `None` if the ray misses it.
/// `direction` must be normalised.
fn ray_sphere(origin: Vec3, direction: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let offset = origin - center;
    let b = offset.dot(direction);
    let c = offset.length_squared() - radius * radius;
    let discriminant = b * b - c;

    if discriminant < 0.0 {
        return None;
    }

    let root = discriminant.sqrt();
    let near = -b - root;
    if near > 0.0 {
        return Some(near);
    }

    let far = -b + root;
    (far > 0.0).then_some(far)
}
