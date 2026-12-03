//! Минимальный пример ECS на `specs`: FRGLib отвечает за окно, ввод и
//! рисование, а состояние мира и логика движения живут в specs.
//!
//! Запуск: `cargo run --example basic-ecs`

use frglib::{Color, Event, FrameClock, Object, Vec2, Window};
use specs::prelude::*;

/// Позиция сущности в мировых координатах окна.
struct Position(Vec2);

impl Component for Position {
    type Storage = VecStorage<Self>;
}

/// Скорость в пикселях в секунду.
struct Velocity(Vec2);

impl Component for Velocity {
    type Storage = VecStorage<Self>;
}

/// Что рисовать: квадрат заданного размера и цвета.
struct Square {
    size: f32,
    color: Color,
}

impl Component for Square {
    type Storage = VecStorage<Self>;
}

/// Ресурс с dt кадра, чтобы системы specs знали, сколько прошло времени.
#[derive(Default)]
struct DeltaTime(f32);

/// Система движения: обновляет позицию и отражает скорость от краёв окна.
struct Move;

impl<'a> System<'a> for Move {
    type SystemData = (
        Read<'a, DeltaTime>,
        WriteStorage<'a, Position>,
        WriteStorage<'a, Velocity>,
    );

    fn run(&mut self, (dt, mut positions, mut velocities): Self::SystemData) {
        let dt = dt.0;
        for (pos, vel) in (&mut positions, &mut velocities).join() {
            pos.0.x += vel.0.x * dt;
            pos.0.y += vel.0.y * dt;

            // Простой отскок от краёв, чтобы сущности оставались в окне.
            if pos.0.x < 40.0 || pos.0.x > 760.0 {
                vel.0.x = -vel.0.x;
                pos.0.x = pos.0.x.clamp(40.0, 760.0);
            }
            if pos.0.y < 40.0 || pos.0.y > 560.0 {
                vel.0.y = -vel.0.y;
                pos.0.y = pos.0.y.clamp(40.0, 560.0);
            }
        }
    }
}

fn main() -> Result<(), frglib::Error> {
    let mut window = Window::builder("FRGLib + specs ECS")
        .size(800, 600)
        .background(Color::rgb(24, 24, 32))
        .build()?;

    let mut world = World::new();
    world.register::<Position>();
    world.register::<Velocity>();
    world.register::<Square>();
    world.insert(DeltaTime::default());

    world
        .create_entity()
        .with(Position(Vec2::new(160.0, 180.0)))
        .with(Velocity(Vec2::new(140.0, 90.0)))
        .with(Square {
            size: 70.0,
            color: Color::rgb(220, 90, 90),
        })
        .build();

    world
        .create_entity()
        .with(Position(Vec2::new(420.0, 320.0)))
        .with(Velocity(Vec2::new(-110.0, 130.0)))
        .with(Square {
            size: 56.0,
            color: Color::rgb(90, 180, 240),
        })
        .build();

    world
        .create_entity()
        .with(Position(Vec2::new(620.0, 140.0)))
        .with(Velocity(Vec2::new(-80.0, -120.0)))
        .with(Square {
            size: 64.0,
            color: Color::rgb(120, 220, 140),
        })
        .build();

    let mut dispatcher = DispatcherBuilder::new().with(Move, "move", &[]).build();
    dispatcher.setup(&mut world);

    let mut clock = FrameClock::new(60.0);

    loop {
        let dt = clock.dt();

        for event in window.poll()? {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),
                _ => {}
            }
        }

        // Передаём dt в specs и запускаем системы.
        world.write_resource::<DeltaTime>().0 = dt;
        dispatcher.dispatch(&world);
        world.maintain();

        // Рендерим по данным ECS: FRGLib только рисует текущее состояние мира.
        window.frame_with(|d| {
            let positions = world.read_storage::<Position>();
            let squares = world.read_storage::<Square>();

            for (pos, square) in (&positions, &squares).join() {
                let half = square.size * 0.5;
                let rect = Object::from_xywh(pos.0.x - half, pos.0.y - half, square.size, square.size);
                d.fill_object(&rect, square.color)?;
            }

            Ok(())
        })?;

        clock.tick();
    }
}
