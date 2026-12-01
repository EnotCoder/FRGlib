//! Fonts and text placed on screen.
//!
//! A [`Font`] parses a TTF/OTF once with [`fontdue`]; a [`Text`] is one rendered
//! string, ready to draw. Both live on this side of the crate, so a caller does
//! not need SDL3_ttf, a surface or an [`Image`](crate::Image) just to put a
//! caption on screen.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use fontdue::{Font as Fontdue, FontSettings};

use crate::graphics::{Color, Object};
use crate::math::{Rect, Vec2};
use crate::window::{Draw, Error};

/// Which point of a [`Text`] its position refers to.
///
/// Every text block is placed by one corner or edge, or by its centre. Centring
/// is the default because that is what a caption on a screen usually does: the
/// caller says where the middle of the text goes and does not have to measure
/// the text first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    /// The centre of the text.
    #[default]
    Center,
    /// The top-left corner.
    TopLeft,
    /// The middle of the top edge.
    Top,
    /// The top-right corner.
    TopRight,
    /// The middle of the left edge.
    Left,
    /// The middle of the right edge.
    Right,
    /// The bottom-left corner.
    BottomLeft,
    /// The middle of the bottom edge.
    Bottom,
    /// The bottom-right corner.
    BottomRight,
}

/// The box `size` covers once `anchor` is pinned to `position`.
///
/// Returns the top-left corner, since that is what a [`Rect`] carries. Kept free
/// of any text or GPU state so the whole placement rule is testable without a
/// window or a font.
fn place(anchor: Anchor, position: Vec2, size: (f32, f32)) -> Rect {
    let (w, h) = size;

    let (dx, dy) = match anchor {
        Anchor::Center => (-w / 2.0, -h / 2.0),
        Anchor::TopLeft => (0.0, 0.0),
        Anchor::Top => (-w / 2.0, 0.0),
        Anchor::TopRight => (-w, 0.0),
        Anchor::Left => (0.0, -h / 2.0),
        Anchor::Right => (-w, -h / 2.0),
        Anchor::BottomLeft => (0.0, -h),
        Anchor::Bottom => (-w / 2.0, -h),
        Anchor::BottomRight => (-w, -h),
    };

    Rect::new(position.x + dx, position.y + dy, w, h)
}

/// One rasterized glyph, kept in the [`Font`]'s cache.
struct CachedGlyph {
    metrics: fontdue::Metrics,
    /// Alpha coverage, one byte per pixel, row major.
    bitmap: Vec<u8>,
}

/// A parsed font, ready to render strings.
///
/// Loading a font is the only fallible step: once it is parsed, [`Text::new`]
/// cannot fail. The font keeps rasterized glyphs in a cache, so a string that
/// changes every frame re-uses the same glyph bitmaps instead of tracing the
/// outlines again.
///
/// ```no_run
/// # fn main() -> Result<(), frglib::Error> {
/// use frglib::{Color, Font, Text};
///
/// let font = Font::from_file("assets/font.otf")?;
/// let hello = Text::new(&font, "Hello", 48.0).color(Color::WHITE);
/// # Ok(())
/// # }
/// ```
pub struct Font {
    font: Fontdue,
    glyphs: RefCell<HashMap<(char, u32), Rc<CachedGlyph>>>,
}

impl Font {
    /// Reads and parses a TTF/OTF from `path`.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, Error> {
        let bytes = std::fs::read(path).map_err(Error::Io)?;
        Self::from_bytes(bytes)
    }

    /// Parses a TTF/OTF already in memory.
    ///
    /// Handy with `include_bytes!`, which keeps the font in the binary and
    /// removes the need to ship a separate file.
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Result<Self, Error> {
        let font = Fontdue::from_bytes(bytes.into(), FontSettings::default())
            .map_err(|message| Error::Font(message.to_string()))?;

        Ok(Font {
            font,
            glyphs: RefCell::new(HashMap::new()),
        })
    }

    /// The cached glyph for `ch` at `size`, rasterizing it on first use.
    fn glyph(&self, ch: char, size: f32) -> Rc<CachedGlyph> {
        let key = (ch, size.to_bits());

        if let Some(glyph) = self.glyphs.borrow().get(&key) {
            return Rc::clone(glyph);
        }

        let (metrics, bitmap) = self.font.rasterize(ch, size);
        let glyph = Rc::new(CachedGlyph { metrics, bitmap });
        self.glyphs.borrow_mut().insert(key, Rc::clone(&glyph));
        glyph
    }

    /// Ascent, descent and line height at `size`.
    ///
    /// A font without the relevant table gets a sensible em-based fallback
    /// instead of a panic: text may sit a little oddly, but it still draws.
    fn line_metrics(&self, size: f32) -> fontdue::LineMetrics {
        self.font
            .horizontal_line_metrics(size)
            .unwrap_or(fontdue::LineMetrics {
                ascent: size * 0.8,
                descent: -size * 0.2,
                line_gap: 0.0,
                new_line_size: size,
            })
    }

    /// Lays `text` out and rasterizes the whole block into one RGBA buffer.
    ///
    /// Lines are split on `\n` and left-aligned. The buffer is cropped to the
    /// visible glyphs, with one transparent pixel of padding so nothing is
    /// clipped at the edges.
    fn rasterize(&self, text: &str, size: f32) -> Rasterized {
        let size = if size.is_finite() && size > 0.0 {
            size
        } else {
            1.0
        };

        let line = self.line_metrics(size);
        let line_height = line.new_line_size.max(1.0);
        let ascent = line.ascent;

        let mut placed = Vec::new();
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;

        for (index, line_text) in text.split('\n').enumerate() {
            let baseline = ascent + index as f32 * line_height;
            let mut pen = 0.0;
            let mut previous = None;

            for ch in line_text.chars() {
                if let Some(left) = previous {
                    // Kerning is expected in pixels by fontdue: it scales the
                    // font's own units for us.
                    pen += self.font.horizontal_kern(left, ch, size).unwrap_or(0.0);
                }

                let glyph = self.glyph(ch, size);
                let metrics = glyph.metrics;

                if metrics.width > 0 && metrics.height > 0 {
                    let x = pen + metrics.xmin as f32;
                    let y = baseline - (metrics.ymin + metrics.height as i32) as f32;

                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x + metrics.width as f32);
                    max_y = max_y.max(y + metrics.height as f32);

                    placed.push((x, y, glyph));
                }

                pen += metrics.advance_width;
                previous = Some(ch);
            }
        }

        if placed.is_empty() {
            return Rasterized::EMPTY;
        }

        // One pixel of padding on every side keeps a fractional pen position
        // from clipping the first or last column of a glyph.
        const PADDING: u32 = 1;

        let width = (max_x - min_x).ceil().max(1.0) as u32 + PADDING * 2;
        let height = (max_y - min_y).ceil().max(1.0) as u32 + PADDING * 2;
        let mut pixels = vec![0u8; width as usize * height as usize * 4];

        for (x, y, glyph) in placed {
            let left = (x - min_x).round() as i32 + PADDING as i32;
            let top = (y - min_y).round() as i32 + PADDING as i32;
            let metrics = glyph.metrics;

            for row in 0..metrics.height {
                for column in 0..metrics.width {
                    let coverage = glyph.bitmap[row * metrics.width + column];

                    if coverage == 0 {
                        continue;
                    }

                    let px = left + column as i32;
                    let py = top + row as i32;

                    if px < 0 || py < 0 || px >= width as i32 || py >= height as i32 {
                        continue;
                    }

                    let index = ((py as u32 * width + px as u32) * 4) as usize;
                    let pixel = &mut pixels[index..index + 4];

                    // The atlas-like white RGB plus coverage in alpha means
                    // one texture can be tinted with any colour at draw time.
                    pixel[0] = 255;
                    pixel[1] = 255;
                    pixel[2] = 255;
                    pixel[3] = coverage.max(pixel[3]);
                }
            }
        }

        Rasterized {
            pixels,
            width,
            height,
        }
    }
}

/// Pixels of one rendered string, shared by every clone of a [`Text`].
struct Rasterized {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
}

impl Rasterized {
    const EMPTY: Rasterized = Rasterized {
        pixels: Vec::new(),
        width: 0,
        height: 0,
    };
}

/// A line or block of text, already rendered and put somewhere on screen.
///
/// Created in one call from a [`Font`], a string and a size:
///
/// ```no_run
/// # fn main() -> Result<(), frglib::Error> {
/// # let font = frglib::Font::from_file("font.otf")?;
/// use frglib::{Color, Text};
///
/// let hello = Text::new(&font, "Hello, world!", 48.0)
///     .color(Color::rgb(236, 240, 248))
///     .at(360.0, 240.0);
///
/// // ...inside the frame closure:
/// // hello.draw(d)?;
/// # Ok(())
/// # }
/// ```
///
/// Cloning a text is cheap: the rendered pixels are shared, only the placement
/// and colour are copied. That makes it practical to keep one rendered string
/// and move a clone every frame.
///
/// Coordinates are screen ones. A [`Draw`] carrying a camera would drag the
/// text around with the world, so [`draw`](Self::draw) takes the camera off for
/// the length of the call and puts it back afterwards -- the same thing
/// [`Button`](crate::Button) and [`Slider`](crate::Slider) do.
#[derive(Clone)]
pub struct Text {
    raster: Rc<Rasterized>,
    position: Vec2,
    anchor: Anchor,
    color: Color,
}

impl Text {
    /// Renders `text` at `size` pixels with `font`, centred on the origin until
    /// it is moved.
    ///
    /// The colour defaults to white; use [`color`](Self::color) to tint it.
    pub fn new(font: &Font, text: impl AsRef<str>, size: f32) -> Self {
        Text {
            raster: Rc::new(font.rasterize(text.as_ref(), size)),
            position: Vec2::ZERO,
            anchor: Anchor::default(),
            color: Color::WHITE,
        }
    }

    /// Moves the anchored point to `(x, y)`.
    pub fn at(mut self, x: f32, y: f32) -> Self {
        self.position = Vec2::new(x, y);
        self
    }

    /// Changes which point of the text the position names.
    ///
    /// Defaults to [`Anchor::Center`].
    pub fn anchored(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }

    /// Tints the text. The glyphs themselves are rendered white, so changing
    /// the colour does not rasterize the font again.
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Width and height of the text, in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.raster.width, self.raster.height)
    }

    /// The area the text covers, in screen pixels.
    pub fn rect(&self) -> Rect {
        let (w, h) = self.size();
        place(self.anchor, self.position, (w as f32, h as f32))
    }

    /// Draws the text at its position.
    ///
    /// The pixels are uploaded to the GPU on every call, so this costs a
    /// texture upload per frame -- the same trade
    /// [`Draw::fill_textured_object`](crate::Draw::fill_textured_object) makes.
    pub fn draw(&self, d: &mut Draw<'_>) -> Result<(), Error> {
        if self.raster.width == 0 || self.raster.height == 0 {
            return Ok(());
        }

        let rect = self.rect();
        let object = Object::from_xywh(
            rect.x + rect.w / 2.0,
            rect.y + rect.h / 2.0,
            rect.w,
            rect.h,
        );

        d.screen_space(|d| {
            d.fill_text_pixels(
                &object,
                (self.raster.width, self.raster.height),
                &self.raster.pixels,
                self.color,
            )
        })
    }

    /// Draws the text centred on `(cx, cy)`, ignoring its own position.
    ///
    /// Used by widgets that place their caption themselves, such as
    /// [`Button`](crate::Button). Coordinates are screen ones; the caller is
    /// expected to have taken the camera off already.
    pub(crate) fn draw_centered(
        &self,
        d: &mut Draw<'_>,
        cx: f32,
        cy: f32,
    ) -> Result<(), Error> {
        if self.raster.width == 0 || self.raster.height == 0 {
            return Ok(());
        }

        let object = Object::from_xywh(
            cx,
            cy,
            self.raster.width as f32,
            self.raster.height as f32,
        );

        d.fill_text_pixels(
            &object,
            (self.raster.width, self.raster.height),
            &self.raster.pixels,
            self.color,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text of a known size, so placement can be checked against numbers.
    const SIZE: (f32, f32) = (100.0, 40.0);

    /// The same font the examples use. Tests are the only place the library
    /// reaches into `examples/`, and `cfg(test)` keeps it out of the shipped
    /// build.
    fn font() -> Font {
        Font::from_bytes(include_bytes!("../../examples/ui/assets/font.otf").to_vec())
            .expect("the example font should parse")
    }

    /// Where `(x, y)` puts a `SIZE` text under each anchor, worked out by hand.
    #[test]
    fn every_anchor_lands_where_it_says() {
        let at = Vec2::new(200.0, 100.0);

        let cases = [
            (Anchor::Center, Rect::new(150.0, 80.0, 100.0, 40.0)),
            (Anchor::TopLeft, Rect::new(200.0, 100.0, 100.0, 40.0)),
            (Anchor::Top, Rect::new(150.0, 100.0, 100.0, 40.0)),
            (Anchor::TopRight, Rect::new(100.0, 100.0, 100.0, 40.0)),
            (Anchor::Left, Rect::new(200.0, 80.0, 100.0, 40.0)),
            (Anchor::Right, Rect::new(100.0, 80.0, 100.0, 40.0)),
            (Anchor::BottomLeft, Rect::new(200.0, 60.0, 100.0, 40.0)),
            (Anchor::Bottom, Rect::new(150.0, 60.0, 100.0, 40.0)),
            (Anchor::BottomRight, Rect::new(100.0, 60.0, 100.0, 40.0)),
        ];

        for (anchor, want) in cases {
            assert_eq!(place(anchor, at, SIZE), want, "anchor {anchor:?}");
        }
    }

    /// The anchored point really is where the caller put it: reading the box
    /// back through the anchor has to give the position again.
    #[test]
    fn the_anchored_point_is_the_position() {
        let position = Vec2::new(320.0, 180.0);

        for anchor in [
            Anchor::Center,
            Anchor::TopLeft,
            Anchor::Top,
            Anchor::TopRight,
            Anchor::Left,
            Anchor::Right,
            Anchor::BottomLeft,
            Anchor::Bottom,
            Anchor::BottomRight,
        ] {
            let rect = place(anchor, position, SIZE);

            let got = match anchor {
                Anchor::Center => (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0),
                Anchor::TopLeft => (rect.x, rect.y),
                Anchor::Top => (rect.x + rect.w / 2.0, rect.y),
                Anchor::TopRight => (rect.x + rect.w, rect.y),
                Anchor::Left => (rect.x, rect.y + rect.h / 2.0),
                Anchor::Right => (rect.x + rect.w, rect.y + rect.h / 2.0),
                Anchor::BottomLeft => (rect.x, rect.y + rect.h),
                Anchor::Bottom => (rect.x + rect.w / 2.0, rect.y + rect.h),
                Anchor::BottomRight => (rect.x + rect.w, rect.y + rect.h),
            };

            assert_eq!(got, (position.x, position.y), "anchor {anchor:?}");
        }
    }

    /// A text is the size of its pixels, wherever it is put.
    #[test]
    fn the_box_keeps_the_texts_own_size() {
        for anchor in [Anchor::Center, Anchor::TopLeft, Anchor::BottomRight] {
            let rect = place(anchor, Vec2::ZERO, SIZE);
            assert_eq!((rect.w, rect.h), SIZE);
        }
    }

    #[test]
    fn rendering_a_string_makes_pixels() {
        let text = Text::new(&font(), "Hello", 32.0);
        let (w, h) = text.size();

        assert!(w > 0, "rendered text should have width");
        assert!(h > 0, "rendered text should have height");
        assert_eq!(w, text.rect().w as u32);
        assert_eq!(h, text.rect().h as u32);
    }

    #[test]
    fn cyrillic_is_rendered_too() {
        let text = Text::new(&font(), "Очки: 120", 28.0);
        let (w, h) = text.size();

        assert!(w > 0);
        assert!(h > 0);
    }

    #[test]
    fn an_empty_string_has_no_pixels() {
        let text = Text::new(&font(), "", 24.0);

        assert_eq!(text.size(), (0, 0));
    }

    #[test]
    fn a_second_line_makes_the_block_taller() {
        let font = font();
        let one = Text::new(&font, "Hi", 24.0);
        let two = Text::new(&font, "Hi\nHo", 24.0);

        assert!(two.size().1 > one.size().1);
    }

    #[test]
    fn cloning_keeps_the_rendered_size_and_can_be_moved() {
        let text = Text::new(&font(), "Hello", 24.0);
        let moved = text.clone().at(100.0, 50.0);

        assert_eq!(text.size(), moved.size());
        assert_eq!(moved.rect().x, 100.0 - moved.rect().w / 2.0);
    }

    #[test]
    fn colour_does_not_change_the_size() {
        let font = font();
        let white = Text::new(&font, "Hello", 24.0);
        let red = Text::new(&font, "Hello", 24.0).color(Color::RED);

        assert_eq!(white.size(), red.size());
    }
}
