use frglib::gpu::glam::Vec3;
use frglib::gpu::Camera3D;

/// Простое управление взглядом: горизонтальный drag поворачивает камеру.
pub struct CameraLook {
    dragging: bool,
    last_x: f32,
    last_y: f32,
    pub sensitivity: f32,
}

impl CameraLook {
    pub fn new() -> Self {
        Self {
            dragging: false,
            last_x: 0.0,
            last_y: 0.0,
            sensitivity: 0.005,
        }
    }

    pub fn begin_drag(&mut self, x: f32, y: f32) {
        self.dragging = true;
        self.last_x = x;
        self.last_y = y;
    }

    pub fn end_drag(&mut self) {
        self.dragging = false;
    }

    /// Возвращает смещение мыши `(dx, dy)` в пикселях во время drag.
    pub fn on_mouse_motion(&mut self, x: f32, y: f32) -> Option<(f32, f32)> {
        if !self.dragging {
            return None;
        }

        let dx = x - self.last_x;
        let dy = y - self.last_y;
        self.last_x = x;
        self.last_y = y;
        Some((dx, dy))
    }

    pub fn camera(&self, pos: Vec3, yaw: f32) -> Camera3D {
        let direction = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        Camera3D::perspective(75.0, 0.1, 100.0)
            .position(pos)
            .target(pos + direction)
    }
}
