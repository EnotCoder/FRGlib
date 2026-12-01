//! Текст в окне: шрифт разбирает и рисует сама библиотека.
//!
//! SDL3_ttf здесь больше не нужен: [`Font`] читает OTF через `fontdue`, а
//! [`Text::new`] одной функцией делает из строки готовый объект с пикселями.
//! Ни `Image`, ни ручной сборки `Object` -- текст сам знает свой размер и умеет
//! ставить себя на экран через [`Anchor`].
//!
//! Шрифт лежит рядом, в `assets/font.otf`, и грузится один раз при запуске.
//!
//! Запуск: `cargo run --example ui-text`

use std::path::PathBuf;

use frglib::{Color, Font, FrameClock, Text, Window};

fn asset(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples/ui/assets")
        .join(name)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let font = Font::from_file(asset("font.otf"))?;

    // Одна функция -- готовый объект текста. Шрифт и строка больше нигде не
    // нужны, а цвет применяется при рисовании, не при растеризации.
    let hello = Text::new(&font, "Hello, world!", 48.0).color(Color::rgb(236, 240, 248));

    let mut window = Window::builder("frglib ui — текст")
        .size(720, 320)
        .resizable(true)
        .background(Color::rgb(24, 26, 34))
        .pixel_art(true)
        .build()?;

    let mut clock = FrameClock::new(60.0);

    loop {
        for event in window.poll()? {
            if event.should_close() {
                return Ok(());
            }
        }

        // Центр считается от настоящего размера окна каждый кадр: WM в
        // tiled-режиме отдаёт окну не те 720x320, что запрошены, и текст,
        // привязанный к стартовому размеру, уехал бы за край. Клон дешёвый:
        // пиксели общие, меняются только позиция и якорь.
        let (vw, vh) = window.size();
        let label = hello.clone().at(vw as f32 / 2.0, vh as f32 / 2.0);

        window.frame_with(|d| label.draw(d))?;

        clock.tick();
    }
}
