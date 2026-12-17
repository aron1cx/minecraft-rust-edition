use std::fmt;

/// A CPU-side mesh vertex. No GPU types.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub color: [f32; 3],
    /// Per-vertex light levels (sky, block), normalized 0.0..=1.0.
    pub light: [f32; 2],
    /// Per-vertex ambient occlusion factor 0.0..=1.0 (1.0 = unoccluded).
    pub ao: f32,
}

impl Vertex {
    pub const fn new(position: [f32; 3], color: [f32; 3]) -> Self {
        Self {
            position,
            color,
            light: [1.0, 1.0],
            ao: 1.0,
        }
    }

    pub const fn with_light_ao(
        position: [f32; 3],
        color: [f32; 3],
        light: [f32; 2],
        ao: f32,
    ) -> Self {
        Self {
            position,
            color,
            light,
            ao,
        }
    }

    /// Little-endian bytes for GPU upload:
    /// position.xyz, color.rgb, light.sky/block, ao, pad.
    pub fn to_le_bytes(self) -> [u8; 36] {
        let mut out = [0u8; 36];
        write_f32s(&mut out, 0, &self.position);
        write_f32s(&mut out, 12, &self.color);
        write_f32s(&mut out, 24, &self.light);
        write_f32s(&mut out, 32, &[self.ao]);
        out
    }
}

fn write_f32s(out: &mut [u8], offset: usize, values: &[f32]) {
    let mut i = 0;
    while i < values.len() {
        let bytes = values[i].to_le_bytes();
        let start = offset + i * 4;
        out[start..start + 4].copy_from_slice(&bytes);
        i += 1;
    }
}

/// Indexed triangle mesh in CPU memory.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn new(vertices: Vec<Vertex>, indices: Vec<u32>) -> Self {
        Self { vertices, indices }
    }

    pub fn vertex_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.vertices.len() * 36);
        for v in &self.vertices {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out
    }

    pub fn index_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.indices.len() * 4);
        for i in &self.indices {
            out.extend_from_slice(&i.to_le_bytes());
        }
        out
    }
}

impl fmt::Display for Mesh {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "mesh(vertices={}, indices={})",
            self.vertices.len(),
            self.indices.len()
        )
    }
}

/// Deterministic unit cube centered at origin, 6 distinct face colors.
/// Faces: front(+Z), back(-Z), right(+X), left(-X), top(+Y), bottom(-Y).
pub fn unit_cube() -> Mesh {
    // 4 vertices per face (24 total) so each face has a solid color.
    let faces: [([[f32; 3]; 4], [f32; 3]); 6] = [
        (
            [
                [-0.5, -0.5, 0.5],
                [0.5, -0.5, 0.5],
                [0.5, 0.5, 0.5],
                [-0.5, 0.5, 0.5],
            ],
            [0.90, 0.35, 0.30],
        ), // front
        (
            [
                [0.5, -0.5, -0.5],
                [-0.5, -0.5, -0.5],
                [-0.5, 0.5, -0.5],
                [0.5, 0.5, -0.5],
            ],
            [0.30, 0.85, 0.45],
        ), // back
        (
            [
                [0.5, -0.5, 0.5],
                [0.5, -0.5, -0.5],
                [0.5, 0.5, -0.5],
                [0.5, 0.5, 0.5],
            ],
            [0.30, 0.55, 0.95],
        ), // right
        (
            [
                [-0.5, -0.5, -0.5],
                [-0.5, -0.5, 0.5],
                [-0.5, 0.5, 0.5],
                [-0.5, 0.5, -0.5],
            ],
            [0.95, 0.80, 0.25],
        ), // left
        (
            [
                [-0.5, 0.5, 0.5],
                [0.5, 0.5, 0.5],
                [0.5, 0.5, -0.5],
                [-0.5, 0.5, -0.5],
            ],
            [0.85, 0.55, 0.95],
        ), // top
        (
            [
                [-0.5, -0.5, -0.5],
                [0.5, -0.5, -0.5],
                [0.5, -0.5, 0.5],
                [-0.5, -0.5, 0.5],
            ],
            [0.35, 0.85, 0.85],
        ), // bottom
    ];

    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for (quad, color) in faces {
        let base = vertices.len() as u32;
        for pos in quad {
            vertices.push(Vertex::new(pos, color));
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Mesh::new(vertices, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_cube_counts() {
        let m = unit_cube();
        assert_eq!(m.vertices.len(), 24);
        assert_eq!(m.indices.len(), 36);
    }

    #[test]
    fn unit_cube_indices_in_range_and_triangles() {
        let m = unit_cube();
        assert_eq!(m.indices.len() % 3, 0);
        for &i in &m.indices {
            assert!((i as usize) < m.vertices.len(), "index {i} out of range");
        }
    }

    #[test]
    fn unit_cube_is_deterministic() {
        assert_eq!(unit_cube(), unit_cube());
    }

    #[test]
    fn unit_cube_positions_within_unit_bounds() {
        let m = unit_cube();
        for v in &m.vertices {
            for c in v.position {
                assert!(
                    (-0.5..=0.5).contains(&c),
                    "position component {c} out of bounds"
                );
            }
        }
    }

    #[test]
    fn vertex_bytes_layout_is_position_color_light_ao_le() {
        let v = Vertex::with_light_ao([1.0, 2.0, 3.0], [0.25, 0.5, 0.75], [0.8, 0.4], 0.6);
        let bytes = v.to_le_bytes();
        assert_eq!(bytes.len(), 36);
        assert_eq!(&bytes[0..4], &1.0f32.to_le_bytes());
        assert_eq!(&bytes[4..8], &2.0f32.to_le_bytes());
        assert_eq!(&bytes[8..12], &3.0f32.to_le_bytes());
        assert_eq!(&bytes[12..16], &0.25f32.to_le_bytes());
        assert_eq!(&bytes[16..20], &0.5f32.to_le_bytes());
        assert_eq!(&bytes[20..24], &0.75f32.to_le_bytes());
        assert_eq!(&bytes[24..28], &0.8f32.to_le_bytes());
        assert_eq!(&bytes[28..32], &0.4f32.to_le_bytes());
        assert_eq!(&bytes[32..36], &0.6f32.to_le_bytes());
    }

    #[test]
    fn mesh_byte_sizes_match() {
        let m = unit_cube();
        assert_eq!(m.vertex_bytes().len(), 24 * 36);
        assert_eq!(m.index_bytes().len(), 36 * 4);
    }
}
