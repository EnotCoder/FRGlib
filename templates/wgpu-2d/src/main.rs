//! 2D shapes and text on a `wgpu` window.
//!
//! Run with `cargo run`; close with Escape or the window button.

use frglib::gpu::{Renderer2D, WgpuWindow};
use frglib::{Color, Event, FrameClock, Keycode, Rect};

const FONT: &[u8] = include_bytes!("../{{asset_dir}}/font.ttf");

fn main() -> Result<(), frglib::gpu::Error> {
    let mut window = WgpuWindow::builder("{{project-name}}")
        .size(900, 600)
        .background(Color::rgb(16, 18, 26))
        .build()?;

    let mut ui = Renderer2D::new(window.gpu());
    let font = ui.load_font(FONT.to_vec())?;

    let mut clock = FrameClock::new(60.0);
    let mut time = 0.0f32;

    loop {
        for event in window.poll()? {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),
                Event::KeyDown {
                    key: Keycode::Escape,
                    ..
                } => return Ok(()),
                _ => {}
            }
        }

        time += clock.dt();

        let Some(mut frame) = window.begin_frame()? else {
            // The window is minimised or the surface is not ready yet.
            clock.tick();
            continue;
        };

        let (width, height) = frame.size;
        let (width, height) = (width as f32, height as f32);

        // `begin` clears the frame, so this is a pure 2D window.
        ui.begin(&frame);

        let card = Rect::new(
            width / 2.0 - 260.0,
            height / 2.0 - 150.0,
            520.0,
            300.0,
        );
        ui.fill_rect(card, Color::rgb(24, 28, 38));
        ui.draw_rect(card, 1.0, Color::rgb(70, 82, 110));

        let bar = Rect::new(width / 2.0 - 220.0, height / 2.0 - 10.0, 440.0, 10.0);
        ui.fill_rect(bar, Color::rgb(38, 42, 54));

        // A bar that pulses between empty and full.
        let pulse = 0.5 + 0.5 * (time * 2.0).sin();
        ui.fill_rect(
            Rect::new(bar.x, bar.y, bar.w * pulse, bar.h),
            Color::rgb(92, 146, 210),
        );

        ui.draw_text_centered(
            font,
            "FRGLib + wgpu",
            width / 2.0,
            height / 2.0 - 90.0,
            40.0,
            Color::WHITE,
        )?;
        ui.draw_text_centered(
            font,
            "Renderer2D: rectangles and text",
            width / 2.0,
            height / 2.0 - 40.0,
            18.0,
            Color::rgb(164, 176, 198),
        )?;

        ui.finish(&mut frame);
        window.present(frame)?;
        clock.tick();
    }
}
