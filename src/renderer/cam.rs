use crate::input::KeyboardState;
use glam::Vec3;
use winit::keyboard::KeyCode;

/// Z-up camera compatible with source engine
pub struct Camera {
    pub pos: glam::Vec3,
    pub yaw: f32,
    pub pitch: f32,
    up: glam::Vec3,
    forward: glam::Vec3,
    right: glam::Vec3,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            pos: glam::vec3(0.0, 0.0, 0.0),
            yaw: 0.0,
            pitch: 0.0,
            up: Vec3::Z,
            forward: Vec3::Y,
            right: Vec3::X,
        }
    }
}

impl Camera {
    pub fn update_vectors(&mut self) {
        let mut front = Vec3::ZERO;
        front.x = self.pitch.to_radians().cos() * self.yaw.to_radians().sin();
        front.y = self.pitch.to_radians().cos() * self.yaw.to_radians().cos();
        front.z = -self.pitch.to_radians().sin();

        self.forward = front.normalize();
        self.right = self.forward.cross(Vec3::Z).normalize();
        self.up = self.right.cross(self.forward).normalize();
    }

    pub fn view_matrix(&self) -> glam::Mat4 {
        glam::Mat4::look_at_rh(self.pos, self.pos + self.forward, self.up)
    }

    pub fn update(&mut self, keyboard: &KeyboardState, delta_time: f32) {
        let mut speed = 512.0;

        if keyboard.is_pressed(KeyCode::Space) {
            speed *= 5.0;
        }

        if keyboard.is_pressed(KeyCode::KeyW) {
            self.pos += self.forward * speed * delta_time;
        }

        if keyboard.is_pressed(KeyCode::KeyS) {
            self.pos -= self.forward * speed * delta_time;
        }

        if keyboard.is_pressed(KeyCode::KeyA) {
            self.pos -= self.right * speed * delta_time;
        }

        if keyboard.is_pressed(KeyCode::KeyD) {
            self.pos += self.right * speed * delta_time;
        }

        if keyboard.is_pressed(KeyCode::ArrowUp) {
            self.pitch -= 1.0 * 100.0 * delta_time;
        }

        if keyboard.is_pressed(KeyCode::ArrowDown) {
            self.pitch += 1.0 * 100.0 * delta_time;
        }

        if keyboard.is_pressed(KeyCode::ArrowLeft) {
            self.yaw -= 1.0 * 100.0 * delta_time;
        }

        if keyboard.is_pressed(KeyCode::ArrowRight) {
            self.yaw += 1.0 * 100.0 * delta_time;
        }

        self.update_vectors();
    }
}
