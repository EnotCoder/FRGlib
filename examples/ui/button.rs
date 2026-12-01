//! Кнопки: три состояния и клик по отпусканию.
//!
//! Подписи -- [`Text`] из `frglib`: шрифт разбирает `fontdue` внутри
//! библиотеки, а кнопка получает готовый текст и ничего не знает про файл
//! шрифта. SDL3_ttf больше не нужен.
//!
//! Кнопки нарисованы поверх мира -- в кадре есть камера, и она не должна
//! уносить интерфейс с собой.
//!
//! Запуск: `cargo run --example ui-button`

use std::path::PathBuf;

use frglib::{
    Button, Camera, Color, Event, Font, FrameClock, Keycode, Object, Rect, Text, Vec2, Window,
};

fn asset(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples/ui/assets")
        .join(name)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let font = Font::from_file(asset("font.otf"))?;
    let white = Color::rgb(238, 242, 250);

    let mut window = Window::builder("frglib ui — кнопки")
        .size(720, 480)
        .background(Color::rgb(22, 24, 32))
        .pixel_art(true)
        .build()?;

    // Статичные подписи рисуются один раз: кнопка забирает их по ссылке.
    let play_text = Text::new(&font, "Играть", 28.0).color(white);
    let sound_text = Text::new(&font, "Звук", 28.0).color(white);
    let quit_text = Text::new(&font, "Выход", 28.0).color(white);

    let mut play = Button::new(Rect::new(60.0, 150.0, 200.0, 56.0));
    let mut sound = Button::new(Rect::new(60.0, 226.0, 200.0, 56.0));
    let mut quit = Button::new(Rect::new(60.0, 302.0, 200.0, 56.0)).with_colors(
        Color::rgb(70, 34, 40),
        Color::rgb(120, 48, 56),
        Color::rgb(180, 70, 78),
    );

    let mut pressed: Vec<Keycode> = Vec::new();
    let mut clock = FrameClock::new(60.0);
    let mut camera = Camera::new(Vec2::new(360.0, 240.0));
    let mut ticks = 0u32;
    let mut sound_on = true;
    let mut marker = Vec2::new(360.0, 240.0);

    loop {
        let dt = clock.dt();
        ticks += 1;

        let events = window.poll()?;

        for event in &events {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),
                Event::KeyDown { key, .. } => {
                    if !pressed.contains(key) {
                        pressed.push(*key);
                    }
                }
                Event::KeyUp { key, .. } => pressed.retain(|&held| held != *key),
                _ => {}
            }
        }

        let held = |key| pressed.contains(&key);
        let mut direction = Vec2::ZERO;
        if held(Keycode::Left) || held(Keycode::A) {
            direction += Vec2::new(-1.0, 0.0);
        }
        if held(Keycode::Right) || held(Keycode::D) {
            direction += Vec2::new(1.0, 0.0);
        }
        if held(Keycode::Up) || held(Keycode::W) {
            direction += Vec2::new(0.0, -1.0);
        }
        if held(Keycode::Down) || held(Keycode::S) {
            direction += Vec2::new(0.0, 1.0);
        }

        // Камера едет за точкой, а кнопки всё равно остаются на экране --
        // ровно ради этого `Button::draw` и снимает камеру.
        marker += direction.normalized() * 160.0 * dt;
        camera.position += (marker - camera.position) * (4.0 * dt).min(1.0);

        // Клик по отпусканию: `update` возвращает true в том кадре, когда
        // клик состоялся, а не когда кнопку нажали.
        if quit.update(&events) {
            return Ok(());
        }
        if sound.update(&events) {
            sound_on = !sound_on;
        }
        if play.update(&events) {
            println!("поиграли: {ticks}");
        }

        let view = window.size();
        let (vw, vh) = (view.0 as f32, view.1 as f32);

        // Строки, которые меняются, просто собираются заново: глифы уже в
        // кеше шрифта, поэтому разбор OTF не повторяется.
        let note = if sound_on {
            "звук: да"
        } else {
            "звук: нет"
        };
        let line = format!(
            "Играть: {}   Звук: {}   Выход: {}",
            name(play.state()),
            name(sound.state()),
            name(quit.state())
        );

        let note_text = Text::new(&font, note, 24.0)
            .color(white)
            .at(vw / 2.0, 60.0);
        let line_text = Text::new(&font, &line, 20.0)
            .color(Color::rgb(150, 162, 190))
            .at(vw / 2.0, vh - 50.0);

        window.frame_with(|d| {
            d.set_camera(camera);

            // Мир под интерфейсом: точка едет и уносит с собой камеру.
            let dot = Object::from_xywh(marker.x, marker.y, 40.0, 40.0);
            let dot_color = if sound_on {
                Color::rgb(70, 200, 150)
            } else {
                Color::rgb(90, 90, 100)
            };
            d.fill_object(&dot, dot_color)?;

            play.draw(d, &play_text)?;
            sound.draw(d, &sound_text)?;
            quit.draw(d, &quit_text)?;

            // Всё это -- интерфейс, `Text::draw` снимает камеру сам.
            note_text.draw(d)?;
            line_text.draw(d)
        })?;

        clock.tick();
    }
}

/// Как называется состояние по-русски, для отладочной строки.
fn name(state: frglib::ButtonState) -> &'static str {
    match state {
        frglib::ButtonState::Idle => "обычная",
        frglib::ButtonState::Hover => "наведение",
        frglib::ButtonState::Pressed => "нажата",
    }
}
