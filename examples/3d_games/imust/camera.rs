use frglib::gpu::glam::Vec3;
use frglib::gpu::Camera3D;

pub struct CameraLook {
    pub yaw: f32,
    dragging: bool,
    last_x: f32,
    sensitivity: f32,
}

impl CameraLook {
    pub fn new(yaw: f32) -> Self {
        Self {
            yaw,
            dragging: false,
            last_x: 0.0,
            sensitivity: 0.005,
        }
    }

    pub fn begin_drag(&mut self, x: f32) {
        self.dragging = true;
        self.last_x = x;
    }

    pub fn end_drag(&mut self) {
        self.dragging = false;
    }

    pub fn on_mouse_motion(&mut self, x: f32) {
        if !self.dragging {
            return;
        }
        let dx = x - self.last_x;
        // Drag left -> look left, drag right -> look right.
        self.yaw += -dx * self.sensitivity;
        self.last_x = x;
    }

    pub fn camera(&self, pos: Vec3) -> Camera3D {
        let look_dir = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin());
        Camera3D::perspective(75.0, 0.1, 100.0)
            .position(pos)
            .target(pos + look_dir)
    }
}
