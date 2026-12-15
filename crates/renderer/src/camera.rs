use std::f32::consts::PI;

/// First-person camera parameters.
/// Matrices are column-major and use wgpu depth range (0..1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub position: [f32; 3],
    /// Yaw in radians. 0 looks toward -Z.
    pub yaw_radians: f32,
    /// Pitch in radians. Positive looks up.
    pub pitch_radians: f32,
    pub fov_y_degrees: f32,
    pub aspect: f32,
    pub near: f32,
    pub far: f32,
}

impl Camera {
    pub fn new(aspect: f32) -> Self {
        Self {
            position: [0.0, 0.0, 2.0],
            yaw_radians: -PI / 2.0,
            pitch_radians: 0.0,
            fov_y_degrees: 70.0,
            aspect,
            near: 0.1,
            far: 1000.0,
        }
    }

    pub fn view_matrix(&self) -> [[f32; 4]; 4] {
        let (sy, cy) = self.yaw_radians.sin_cos();
        let (sp, cp) = self.pitch_radians.sin_cos();
        // Minecraft-like: yaw 0 points to -Z, positive yaw turns toward -X.
        let forward = normalize([cy * cp, sp, sy * cp]);
        let up = [0.0, 1.0, 0.0];
        look_to_rh(self.position, forward, up)
    }

    pub fn projection_matrix(&self) -> [[f32; 4]; 4] {
        perspective_rh_zo(
            self.fov_y_degrees.to_radians(),
            self.aspect,
            self.near,
            self.far,
        )
    }

    pub fn view_projection_matrix(&self) -> [[f32; 4]; 4] {
        mul_mat4(self.projection_matrix(), self.view_matrix())
    }
}

fn look_to_rh(eye: [f32; 3], dir: [f32; 3], up: [f32; 3]) -> [[f32; 4]; 4] {
    let f = normalize(dir);
    let s = normalize(cross(f, up));
    let u = cross(s, f);
    // Column-major.
    [
        [s[0], u[0], -f[0], 0.0],
        [s[1], u[1], -f[1], 0.0],
        [s[2], u[2], -f[2], 0.0],
        [-dot(s, eye), -dot(u, eye), dot(f, eye), 1.0],
    ]
}

fn perspective_rh_zo(fov_y_radians: f32, aspect: f32, near: f32, far: f32) -> [[f32; 4]; 4] {
    let f = 1.0 / (fov_y_radians * 0.5).tan();
    let a = f / aspect;
    let b = far / (near - far);
    let c = (near * far) / (near - far);
    [
        [a, 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, b, -1.0],
        [0.0, 0.0, c, 0.0],
    ]
}

fn mul_mat4(a: [[f32; 4]; 4], b: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut out = [[0.0; 4]; 4];
    let mut col = 0;
    while col < 4 {
        let mut row = 0;
        while row < 4 {
            out[col][row] = a[0][row] * b[col][0]
                + a[1][row] * b[col][1]
                + a[2][row] * b[col][2]
                + a[3][row] * b[col][3];
            row += 1;
        }
        col += 1;
    }
    out
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len == 0.0 {
        return [0.0, 0.0, 0.0];
    }
    [v[0] / len, v[1] / len, v[2] / len]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-5, "{a} != {b}");
    }

    fn assert_mat_near(actual: [[f32; 4]; 4], expected: [[f32; 4]; 4]) {
        for c in 0..4 {
            for r in 0..4 {
                approx_eq(actual[c][r], expected[c][r]);
            }
        }
    }

    #[test]
    fn perspective_rh_zo_has_wgpu_depth_range() {
        let m = perspective_rh_zo(90_f32.to_radians(), 1.0, 1.0, 10.0);
        // near plane maps to 0, far plane maps to 1 in wgpu.
        let near_clip = mul_mat4_vec4(m, [0.0, 0.0, -1.0, 1.0]);
        let far_clip = mul_mat4_vec4(m, [0.0, 0.0, -10.0, 1.0]);
        approx_eq(near_clip[2] / near_clip[3], 0.0);
        approx_eq(far_clip[2] / far_clip[3], 1.0);
        // right-handed: forward is -Z, so projected w is -z.
        approx_eq(near_clip[3], 1.0);
    }

    #[test]
    fn look_to_rh_looks_down_negative_z() {
        let m = look_to_rh([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);
        let expected = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        assert_mat_near(m, expected);
    }

    #[test]
    fn camera_default_uses_minecraft_like_fov() {
        let cam = Camera::new(16.0 / 9.0);
        assert_eq!(cam.fov_y_degrees, 70.0);
        let view = cam.view_matrix();
        // Looking toward -Z from z=2 should translate camera by -2 in view Z.
        let p = mul_mat4_vec4(view, [0.0, 0.0, 0.0, 1.0]);
        approx_eq(p[0], 0.0);
        approx_eq(p[1], 0.0);
        approx_eq(p[2], -2.0);
        approx_eq(p[3], 1.0);
    }

    #[test]
    fn view_projection_is_projection_times_view() {
        let cam = Camera::new(1.0);
        let vp = cam.view_projection_matrix();
        let expected = mul_mat4(cam.projection_matrix(), cam.view_matrix());
        assert_mat_near(vp, expected);
    }

    fn mul_mat4_vec4(m: [[f32; 4]; 4], v: [f32; 4]) -> [f32; 4] {
        let mut out = [0.0; 4];
        for row in 0..4 {
            out[row] = m[0][row] * v[0] + m[1][row] * v[1] + m[2][row] * v[2] + m[3][row] * v[3];
        }
        out
    }
}
