//! Text, a button and a slider on top of a black window.
//!
//! Run with `cargo run`; close with Escape. The font is embedded into the
//! binary, so the example works without a path to an asset directory.

use frglib::{Button, Color, Event, Font, FrameClock, Keycode, Rect, Slider, Text, Window};

const FONT: &[u8] = include_bytes!("../{{asset_dir}}/font.ttf");

fn main() -> Result<(), frglib::Error> {
    let font = Font::from_bytes(FONT.to_vec())?;

    let mut window = Window::builder("{{project-name}}")
        .size(800, 600)
        .resizable(false)
        .background(Color::BLACK)
        .build()?;

    let white = Color::rgb(238, 242, 250);
    let muted = Color::rgb(150, 162, 190);

    let title = Text::new(&font, "FRGLib UI", 40.0)
        .color(white)
        .at(400.0, 110.0);
    let hint = Text::new(&font, "Move the slider and click the button", 18.0)
        .color(muted)
        .at(400.0, 160.0);
    let button_text = Text::new(&font, "Click me", 24.0).color(white);

    let mut button = Button::new(Rect::new(300.0, 360.0, 200.0, 56.0));
    let mut slider =
        Slider::new(Rect::new(250.0, 280.0, 300.0, 24.0)).with_range(0.0, 1.0, 0.05);
    slider.set_value(0.5);

    let mut clicks = 0u32;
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
                _ => {}
            }
        }

        if button.update(&events) {
            clicks += 1;
        }
        slider.update(&events);

        let value = format!("value: {:.2}", slider.fraction());
        let value_text = Text::new(&font, &value, 20.0)
            .color(muted)
            .at(400.0, 235.0);
        let counter = format!("clicks: {clicks}");
        let counter_text = Text::new(&font, &counter, 20.0)
            .color(muted)
            .at(400.0, 450.0);

        window.frame_with(|d| {
            title.draw(d)?;
            hint.draw(d)?;
            value_text.draw(d)?;
            slider.draw(d)?;
            button.draw(d, &button_text)?;
            counter_text.draw(d)
        })?;

        clock.tick();
    }
}
