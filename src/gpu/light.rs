//! Lights for the built-in 3D shader.
//!
//! [`Renderer3D`](super::Renderer3D) keeps a list of lights that every
//! [`Material::Lit`](super::Material::Lit) draw uses. The built-in shader
//! supports up to [`MAX_LIGHTS`] of them, mixing directional/sun, point, spot
//! and area lights freely.

use glam::{Vec2, Vec3};

use crate::graphics::Color;

/// How many lights the built-in shader can use at once.
pub const MAX_LIGHTS: usize = 8;

/// What kind of source a [`Light`] is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LightKind {
    /// Parallel rays from a far-away source.
    Directional {
        /// The direction the light travels, from the source towards the scene.
        direction: Vec3,
    },
    /// Parallel rays from the sun (same shading model as a directional light).
    Sun {
        /// The direction the light travels, from the sun towards the scene.
        direction: Vec3,
    },
    /// A point source that falls off with distance.
    Point {
        /// Where the light sits in world space.
        position: Vec3,
        /// Distance at which the light has fallen off substantially.
        range: f32,
    },
    /// A cone-shaped spotlight that falls off with distance.
    Spot {
        /// Where the light sits in world space.
        position: Vec3,
        /// The direction the spotlight points.
        direction: Vec3,
        /// Distance at which the light has fallen off substantially.
        range: f32,
        /// Inner cone angle in radians (full brightness inside).
        inner_angle: f32,
        /// Outer cone angle in radians (fades out to zero by this angle).
        outer_angle: f32,
    },
    /// A rectangular area light (plane) with a practical soft-light approximation.
    Area {
        /// Center of the emitting plane in world space.
        position: Vec3,
        /// Direction the plane emits light in (its normal).
        direction: Vec3,
        /// Distance at which the light has fallen off substantially.
        range: f32,
        /// Width and height of the emitting plane.
        size: Vec2,
    },
}

/// One light in a scene.
///
/// Colours are ordinary sRGB [`Color`] values; the renderer converts them to
/// linear space together with the rest of the scene. `intensity` scales the
/// contribution, so `1.0` is the neutral value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light {
    /// The light source kind and its geometry.
    pub kind: LightKind,
    /// Light colour.
    pub color: Color,
    /// Multiplier applied to the colour.
    pub intensity: f32,
}

impl Light {
    /// A directional light travelling in `direction`.
    ///
    /// The default intensity is `1.0`. A zero direction is normalized to point
    /// straight down by the renderer.
    pub fn directional(direction: Vec3, color: Color) -> Self {
        Light {
            kind: LightKind::Directional { direction },
            color,
            intensity: 1.0,
        }
    }

    /// A sun light travelling in `direction`.
    ///
    /// This behaves like a directional light, but is named explicitly as the sun.
    pub fn sun(direction: Vec3, color: Color) -> Self {
        Light {
            kind: LightKind::Sun { direction },
            color,
            intensity: 1.0,
        }
    }

    /// A point light at `position` with a default range of 10 world units.
    pub fn point(position: Vec3, color: Color) -> Self {
        Light {
            kind: LightKind::Point {
                position,
                range: 10.0,
            },
            color,
            intensity: 1.0,
        }
    }

    /// A spotlight at `position` pointing in `direction`.
    ///
    /// Defaults: range 10, inner angle 30 degrees, outer angle 45 degrees.
    pub fn spot(position: Vec3, direction: Vec3, color: Color) -> Self {
        Light {
            kind: LightKind::Spot {
                position,
                direction,
                range: 10.0,
                inner_angle: 30.0_f32.to_radians(),
                outer_angle: 45.0_f32.to_radians(),
            },
            color,
            intensity: 1.0,
        }
    }

    /// A rectangular area (plane) light centered at `position`.
    ///
    /// `direction` is the emission normal of the plane. Defaults: range 10,
    /// size 1x1.
    pub fn area(position: Vec3, direction: Vec3, color: Color) -> Self {
        Light {
            kind: LightKind::Area {
                position,
                direction,
                range: 10.0,
                size: Vec2::splat(1.0),
            },
            color,
            intensity: 1.0,
        }
    }

    /// Changes the intensity, clamping it to a non-negative value.
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.max(0.0);
        self
    }

    /// Changes the range of a point/spot/area light. Directional/sun lights ignore it.
    pub fn with_range(mut self, range: f32) -> Self {
        let range = range.max(0.0);
        match &mut self.kind {
            LightKind::Point { range: value, .. }
            | LightKind::Spot { range: value, .. }
            | LightKind::Area { range: value, .. } => *value = range,
            LightKind::Directional { .. } | LightKind::Sun { .. } => {}
        }
        self
    }

    /// Sets the spotlight cone angles in radians. Only affects spot lights.
    ///
    /// `inner` is clamped to >= 0, `outer` is clamped to >= `inner`.
    pub fn with_cone(mut self, inner_angle: f32, outer_angle: f32) -> Self {
        if let LightKind::Spot {
            inner_angle: inner,
            outer_angle: outer,
            ..
        } = &mut self.kind
        {
            let inner_clamped = inner_angle.max(0.0);
            *inner = inner_clamped;
            *outer = outer_angle.max(inner_clamped);
        }
        self
    }

    /// Sets the emitting plane size. Only affects area lights.
    pub fn with_size(mut self, size: Vec2) -> Self {
        if let LightKind::Area { size: value, .. } = &mut self.kind {
            *value = Vec2::new(size.x.max(0.0), size.y.max(0.0));
        }
        self
    }

    /// The direction a directional/sun/spot/area light uses, if present.
    pub fn direction(&self) -> Option<Vec3> {
        match self.kind {
            LightKind::Directional { direction }
            | LightKind::Sun { direction }
            | LightKind::Spot { direction, .. }
            | LightKind::Area { direction, .. } => Some(direction),
            LightKind::Point { .. } => None,
        }
    }

    /// The position of a point/spot/area light, if present.
    pub fn position(&self) -> Option<Vec3> {
        match self.kind {
            LightKind::Point { position, .. }
            | LightKind::Spot { position, .. }
            | LightKind::Area { position, .. } => Some(position),
            LightKind::Directional { .. } | LightKind::Sun { .. } => None,
        }
    }

    /// Spotlight cone angles (inner, outer) in radians, if this is a spot light.
    pub fn cone_angles(&self) -> Option<(f32, f32)> {
        match self.kind {
            LightKind::Spot {
                inner_angle,
                outer_angle,
                ..
            } => Some((inner_angle, outer_angle)),
            _ => None,
        }
    }

    /// Emitting plane size, if this is an area light.
    pub fn area_size(&self) -> Option<Vec2> {
        match self.kind {
            LightKind::Area { size, .. } => Some(size),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_start_at_full_intensity() {
        let directional = Light::directional(Vec3::NEG_Y, Color::WHITE);
        let sun = Light::sun(Vec3::NEG_Y, Color::WHITE);
        let point = Light::point(Vec3::ZERO, Color::RED);
        let spot = Light::spot(Vec3::ZERO, Vec3::NEG_Z, Color::GREEN);
        let area = Light::area(Vec3::ZERO, Vec3::NEG_Y, Color::BLUE);

        assert_eq!(directional.intensity, 1.0);
        assert_eq!(sun.intensity, 1.0);
        assert_eq!(point.intensity, 1.0);
        assert_eq!(spot.intensity, 1.0);
        assert_eq!(area.intensity, 1.0);
    }

    #[test]
    fn intensity_and_range_are_clamped() {
        let light = Light::point(Vec3::ZERO, Color::WHITE)
            .with_intensity(-2.0)
            .with_range(-5.0);
        assert_eq!(light.intensity, 0.0);
        assert!(matches!(light.kind, LightKind::Point { range: 0.0, .. }));

        let spot = Light::spot(Vec3::ZERO, Vec3::NEG_Z, Color::WHITE).with_range(-1.0);
        assert!(matches!(spot.kind, LightKind::Spot { range: 0.0, .. }));

        let area = Light::area(Vec3::ZERO, Vec3::NEG_Y, Color::WHITE).with_range(-1.0);
        assert!(matches!(area.kind, LightKind::Area { range: 0.0, .. }));
    }

    #[test]
    fn accessors_only_answer_for_their_own_kind() {
        let directional = Light::directional(Vec3::NEG_Y, Color::WHITE);
        let sun = Light::sun(Vec3::NEG_Y, Color::WHITE);
        let point = Light::point(Vec3::ZERO, Color::WHITE);
        let spot = Light::spot(Vec3::ONE, Vec3::Z, Color::WHITE);
        let area = Light::area(Vec3::ONE, Vec3::Y, Color::WHITE).with_size(Vec2::new(2.0, 3.0));

        assert_eq!(directional.direction(), Some(Vec3::NEG_Y));
        assert_eq!(directional.position(), None);
        assert_eq!(sun.direction(), Some(Vec3::NEG_Y));
        assert_eq!(sun.position(), None);
        assert_eq!(point.position(), Some(Vec3::ZERO));
        assert_eq!(point.direction(), None);
        assert_eq!(spot.position(), Some(Vec3::ONE));
        assert_eq!(spot.direction(), Some(Vec3::Z));
        assert!(spot.area_size().is_none());
        assert_eq!(area.position(), Some(Vec3::ONE));
        assert_eq!(area.direction(), Some(Vec3::Y));
        assert_eq!(area.area_size(), Some(Vec2::new(2.0, 3.0)));
    }

    #[test]
    fn spot_cone_and_area_size_are_clamped() {
        let spot = Light::spot(Vec3::ZERO, Vec3::NEG_Z, Color::WHITE).with_cone(-1.0, 0.2);
        assert_eq!(spot.cone_angles(), Some((0.0, 0.2)));

        let spot = Light::spot(Vec3::ZERO, Vec3::NEG_Z, Color::WHITE).with_cone(1.0, 0.5);
        assert_eq!(spot.cone_angles(), Some((1.0, 1.0)));

        let area = Light::area(Vec3::ZERO, Vec3::NEG_Y, Color::WHITE).with_size(Vec2::new(-1.0, 2.0));
        assert_eq!(area.area_size(), Some(Vec2::new(0.0, 2.0)));
    }
}
