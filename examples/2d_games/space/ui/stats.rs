//! Компактная строка состояния в правом нижнем углу: FPS и зум.
//!
//! В HUD наверху остаются только время и слои, а эти два числа -- служебные,
//! поэтому им хватает отдельной плашки у противоположного края.

use frglib::{Anchor, Draw, Vec2};

use super::hud::{HudTexts, FPS_LABEL, ZOOM_LABEL};
use super::{draw_panel, Ui};
use crate::consts::{STATS_BLOCK_GAP, STATS_GAP, STATS_MARGIN, STATS_PADDING};

impl Ui<'_> {
    /// Рисует FPS и текущий зум в правом нижнем углу.
    pub fn draw_stats(
        &self,
        d: &mut Draw,
        texts: &HudTexts,
        window: Vec2,
    ) -> Result<(), frglib::Error> {
        let fps_key = self.dim.text(FPS_LABEL);
        let fps_value = self.value.text(&texts.fps);
        let zoom_key = self.dim.text(ZOOM_LABEL);
        let zoom_value = self.value.text(&texts.zoom);

        let row_height = [
            fps_key.size().1,
            fps_value.size().1,
            zoom_key.size().1,
            zoom_value.size().1,
        ]
        .into_iter()
        .max()
        .unwrap_or(0) as f32;

        // Ширины считаем до переноса строк в замыкание: `Text` потребляется
        // `.at`, а размер после этого уже не прочитать.
        let fps_key_w = fps_key.size().0 as f32;
        let fps_value_w = fps_value.size().0 as f32;
        let zoom_key_w = zoom_key.size().0 as f32;
        let zoom_value_w = zoom_value.size().0 as f32;

        let scale = self.scale;
        let gap = self.px(STATS_GAP);
        let block_gap = self.px(STATS_BLOCK_GAP);
        let padding = self.size(STATS_PADDING);
        let margin = self.size(STATS_MARGIN);

        let content_width =
            fps_key_w + gap + fps_value_w + block_gap + zoom_key_w + gap + zoom_value_w;

        let width = content_width + padding.x * 2.0;
        let height = row_height + padding.y * 2.0;
        let x = window.x - margin.x - width;
        let y = window.y - margin.y - height;
        let text_y = y + padding.y;

        d.screen_space(|d| {
            draw_panel(d, x, y, width, height, None, scale)?;

            let mut cursor = x + padding.x;

            fps_key
                .at(cursor, text_y)
                .anchored(Anchor::TopLeft)
                .draw(d)?;
            cursor += fps_key_w + gap;

            fps_value
                .at(cursor, text_y)
                .anchored(Anchor::TopLeft)
                .draw(d)?;
            cursor += fps_value_w + block_gap;

            zoom_key
                .at(cursor, text_y)
                .anchored(Anchor::TopLeft)
                .draw(d)?;
            cursor += zoom_key_w + gap;

            zoom_value
                .at(cursor, text_y)
                .anchored(Anchor::TopLeft)
                .draw(d)?;

            Ok(())
        })
    }
}
