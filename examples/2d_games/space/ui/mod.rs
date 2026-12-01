//! Интерфейс: карточка тела, HUD, подсказки и подписи.
//!
//! У каждой панели есть общий фон, рамка и акцентная полоса слева, поэтому
//! оформление живёт здесь, а раскладка -- в соседних модулях.
//!
//! Текст рисует сам `frglib`: один [`Font`] на всё, а [`TextStyle`] -- это
//! кегль и цвет, из которых строка делается одной функцией. Старое деление на
//! «кэши» исчезло: глифы кеширует [`Font`], а собранная строка стоит дёшево.

mod controls;
mod hud;
mod info;
mod labels;
mod stats;

pub use hud::HudState;
pub use info::{moon_info, planet_info, sun_info, BodyInfo};
pub use labels::collect_name_labels;

use frglib::{Color, Draw, Font, Object, Text, Vec2};

use crate::consts::{
    FONT_HUD, FONT_TITLE, PANEL_ACCENT_WIDTH, PANEL_BG, PANEL_BORDER, PANEL_SEPARATOR, TEXT_ACCENT,
    TEXT_BODY, TEXT_BRIGHT, TEXT_DIM, TEXT_GOOD, TEXT_SHADOW, TEXT_TITLE, TEXT_WARN,
};

/// Кегль и цвет строки интерфейса.
///
/// Копирует то, что раньше было зашито в замыкание кэша: шрифт, размер и
/// цвет. `text` собирает из этого готовый [`Text`].
pub struct TextStyle<'a> {
    font: &'a Font,
    size: f32,
    color: Color,
}

impl TextStyle<'_> {
    /// Строка этого стиля. Повторный вызов не разбирает шрифт заново: глифы
    /// уже в кеше [`Font`].
    pub fn text(&self, text: impl AsRef<str>) -> Text {
        Text::new(self.font, text, self.size).color(self.color)
    }
}

/// Владелец стилей текста и всех панелей интерфейса.
pub struct Ui<'a> {
    title: TextStyle<'a>,
    body: TextStyle<'a>,
    value: TextStyle<'a>,
    accent: TextStyle<'a>,
    good: TextStyle<'a>,
    warn: TextStyle<'a>,
    dim: TextStyle<'a>,
    shadow: TextStyle<'a>,
    /// Множитель для всех размеров интерфейса. Равен плотности пикселей окна:
    /// на телефоне и HiDPI-мониторе панели и отступы растут вместе со шрифтом.
    scale: f32,
}

impl<'a> Ui<'a> {
    /// Создаёт стили текста: крупный для заголовка карточки и меньший для
    /// всего остального.
    ///
    /// `scale` -- плотность пикселей окна; кегли умножаются на неё, а отступы
    /// и панели растягивает [`Ui::px`] и [`Ui::size`].
    pub fn new(font: &'a Font, scale: f32) -> Self {
        let scale = scale.max(1.0);

        let title_size = FONT_TITLE * scale;
        let hud_size = FONT_HUD * scale;

        let style = |size: f32, color: Color| TextStyle {
            font,
            size,
            color,
        };

        Self {
            title: style(title_size, TEXT_TITLE),
            body: style(hud_size, TEXT_BODY),
            value: style(hud_size, TEXT_BRIGHT),
            accent: style(hud_size, TEXT_ACCENT),
            good: style(hud_size, TEXT_GOOD),
            warn: style(hud_size, TEXT_WARN),
            dim: style(hud_size, TEXT_DIM),
            shadow: style(hud_size, TEXT_SHADOW),
            scale,
        }
    }

    /// Размер из `consts.rs` в пикселях экрана.
    pub(super) fn px(&self, value: f32) -> f32 {
        value * self.scale
    }

    /// То же для парных размеров: отступов, полей и размеров панелей.
    pub(super) fn size(&self, value: Vec2) -> Vec2 {
        value * self.scale
    }
}

/// Фон, рамка и акцентная полоса панели. Координаты -- экранные.
///
/// `scale` -- плотность пикселей: ширина акцентной полосы задана в тех же
/// условных единицах, что и остальная раскладка.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_panel(
    d: &mut Draw,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    accent: Option<Color>,
    scale: f32,
) -> Result<(), frglib::Error> {
    let panel = Object::from_xywh(x + width * 0.5, y + height * 0.5, width, height);

    d.fill_object(&panel, PANEL_BG)?;
    d.draw_object(&panel, PANEL_BORDER)?;

    if let Some(color) = accent {
        let bar_width = PANEL_ACCENT_WIDTH * scale;
        let bar = Object::from_xywh(x + bar_width * 0.5, y + height * 0.5, bar_width, height);

        d.fill_object(&bar, color)?;
    }

    Ok(())
}

/// Тонкая линия внутри панели.
pub(super) fn draw_separator(
    d: &mut Draw,
    x: f32,
    y: f32,
    width: f32,
    scale: f32,
) -> Result<(), frglib::Error> {
    d.fill_object(
        &Object::from_xywh(x + width * 0.5, y + 0.5, width, scale.max(1.0)),
        PANEL_SEPARATOR,
    )
}
