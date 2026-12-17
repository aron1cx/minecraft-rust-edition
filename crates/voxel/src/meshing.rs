use crate::{BlockId, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH, ChunkBlocks, Mesh, Vertex};

/// Neighbor chunks for boundary culling. None = treat as air (so border faces render).
#[derive(Debug, Clone, Copy, Default)]
pub struct ChunkNeighbors<'a> {
    pub neg_x: Option<&'a ChunkBlocks>,
    pub pos_x: Option<&'a ChunkBlocks>,
    pub neg_z: Option<&'a ChunkBlocks>,
    pub pos_z: Option<&'a ChunkBlocks>,
}

/// Optional per-chunk light data (sky/block), indexed as y*z*x within chunk dims.
#[derive(Debug, Clone, Copy)]
pub struct ChunkLightView<'a> {
    pub sky: &'a [u8],
    pub block: &'a [u8],
}

impl<'a> ChunkLightView<'a> {
    #[inline]
    fn idx(x: usize, y: usize, z: usize) -> usize {
        (y * CHUNK_DEPTH + z) * CHUNK_WIDTH + x
    }

    fn get(&self, x: i32, y: i32, z: i32) -> (u8, u8) {
        if x < 0
            || y < 0
            || z < 0
            || x >= CHUNK_WIDTH as i32
            || y >= CHUNK_HEIGHT as i32
            || z >= CHUNK_DEPTH as i32
        {
            return (15, 0);
        }
        let i = Self::idx(x as usize, y as usize, z as usize);
        (
            self.sky.get(i).copied().unwrap_or(15),
            self.block.get(i).copied().unwrap_or(0),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Face {
    normal: [i32; 3],
    verts: [[i32; 3]; 4],
    color: [u8; 3],
}

const FACES: [Face; 6] = [
    Face {
        normal: [1, 0, 0],
        verts: [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]],
        color: [140, 140, 140],
    },
    Face {
        normal: [-1, 0, 0],
        verts: [[0, 0, 1], [0, 1, 1], [0, 1, 0], [0, 0, 0]],
        color: [120, 120, 120],
    },
    Face {
        normal: [0, 1, 0],
        verts: [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]],
        color: [180, 180, 180],
    },
    Face {
        normal: [0, -1, 0],
        verts: [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
        color: [100, 100, 100],
    },
    Face {
        normal: [0, 0, 1],
        verts: [[1, 0, 1], [1, 1, 1], [0, 1, 1], [0, 0, 1]],
        color: [160, 160, 160],
    },
    Face {
        normal: [0, 0, -1],
        verts: [[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 0, 0]],
        color: [130, 130, 130],
    },
];

fn color_for(block: BlockId, face_color: [u8; 3]) -> [f32; 3] {
    let id = block.0 as f32;
    let tint = ((id * 0.07) % 0.2) - 0.1;
    [
        (face_color[0] as f32 / 255.0 + tint).clamp(0.0, 1.0),
        (face_color[1] as f32 / 255.0 + tint).clamp(0.0, 1.0),
        (face_color[2] as f32 / 255.0 + tint).clamp(0.0, 1.0),
    ]
}

fn sample_light(light: Option<ChunkLightView<'_>>, x: i32, y: i32, z: i32) -> [f32; 2] {
    let (sky, block) = light.map(|l| l.get(x, y, z)).unwrap_or((15, 0));
    [sky as f32 / 15.0, block as f32 / 15.0]
}

fn is_opaque_at(
    chunk: &ChunkBlocks,
    neighbors: &ChunkNeighbors<'_>,
    x: i32,
    y: i32,
    z: i32,
) -> bool {
    !get_block(chunk, neighbors, x, y, z).is_air()
}

fn vertex_ao(side1: bool, side2: bool, corner: bool) -> f32 {
    // Classic voxel AO: 0..3 occluded neighbors.
    let occ = if side1 && side2 {
        3
    } else {
        (side1 as u8 + side2 as u8 + corner as u8) as i32
    };
    (3 - occ) as f32 / 3.0
}

fn face_ao(
    chunk: &ChunkBlocks,
    neighbors: &ChunkNeighbors<'_>,
    x: i32,
    y: i32,
    z: i32,
    face: &Face,
) -> [f32; 4] {
    // Compute AO per face vertex using neighbor blocks around the face.
    // For simplicity use normal-adjacent plane sampling.
    let n = face.normal;
    // Tangent axes for the face's quad corners in the vertex order.
    let mut out = [1.0; 4];
    for (i, v) in face.verts.iter().enumerate() {
        // Vertex position relative to block min corner gives which side on the face plane.
        let sx = if v[0] == 0 { -1 } else { 1 };
        let sy = if v[1] == 0 { -1 } else { 1 };
        let sz = if v[2] == 0 { -1 } else { 1 };
        let (side1, side2, corner) = if n[0] != 0 {
            let bx = x + n[0];
            (
                is_opaque_at(chunk, neighbors, bx, y + sy, z),
                is_opaque_at(chunk, neighbors, bx, y, z + sz),
                is_opaque_at(chunk, neighbors, bx, y + sy, z + sz),
            )
        } else if n[1] != 0 {
            let by = y + n[1];
            (
                is_opaque_at(chunk, neighbors, x + sx, by, z),
                is_opaque_at(chunk, neighbors, x, by, z + sz),
                is_opaque_at(chunk, neighbors, x + sx, by, z + sz),
            )
        } else {
            let bz = z + n[2];
            (
                is_opaque_at(chunk, neighbors, x + sx, y, bz),
                is_opaque_at(chunk, neighbors, x, y + sy, bz),
                is_opaque_at(chunk, neighbors, x + sx, y + sy, bz),
            )
        };
        out[i] = vertex_ao(side1, side2, corner);
    }
    out
}

fn get_block(
    chunk: &ChunkBlocks,
    neighbors: &ChunkNeighbors<'_>,
    x: i32,
    y: i32,
    z: i32,
) -> BlockId {
    if y < 0 || y >= CHUNK_HEIGHT as i32 {
        return BlockId::AIR;
    }
    if x >= 0 && x < CHUNK_WIDTH as i32 && z >= 0 && z < CHUNK_DEPTH as i32 {
        return chunk.get(x, y, z).unwrap_or(BlockId::AIR);
    }
    if x < 0 {
        return neighbors
            .neg_x
            .and_then(|c| c.get(CHUNK_WIDTH as i32 - 1, y, z).ok())
            .unwrap_or(BlockId::AIR);
    }
    if x >= CHUNK_WIDTH as i32 {
        return neighbors
            .pos_x
            .and_then(|c| c.get(0, y, z).ok())
            .unwrap_or(BlockId::AIR);
    }
    if z < 0 {
        return neighbors
            .neg_z
            .and_then(|c| c.get(x, y, CHUNK_DEPTH as i32 - 1).ok())
            .unwrap_or(BlockId::AIR);
    }
    if z >= CHUNK_DEPTH as i32 {
        return neighbors
            .pos_z
            .and_then(|c| c.get(x, y, 0).ok())
            .unwrap_or(BlockId::AIR);
    }
    BlockId::AIR
}

pub fn mesh_chunk_naive(chunk: &ChunkBlocks, neighbors: &ChunkNeighbors<'_>) -> Mesh {
    mesh_chunk_naive_lit(chunk, neighbors, None)
}

pub fn mesh_chunk_naive_lit(
    chunk: &ChunkBlocks,
    neighbors: &ChunkNeighbors<'_>,
    light: Option<ChunkLightView<'_>>,
) -> Mesh {
    let mut vertices: Vec<Vertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for y in 0..CHUNK_HEIGHT as i32 {
        for z in 0..CHUNK_DEPTH as i32 {
            for x in 0..CHUNK_WIDTH as i32 {
                let block = chunk.get(x, y, z).unwrap_or(BlockId::AIR);
                if block.is_air() {
                    continue;
                }
                for face in &FACES {
                    let nx = x + face.normal[0];
                    let ny = y + face.normal[1];
                    let nz = z + face.normal[2];
                    if !get_block(chunk, neighbors, nx, ny, nz).is_air() {
                        continue;
                    }
                    let base = vertices.len() as u32;
                    let col = color_for(block, face.color);
                    let face_light = sample_light(light, nx, ny, nz);
                    let aos = face_ao(chunk, neighbors, x, y, z, face);
                    for (vi, v) in face.verts.iter().enumerate() {
                        vertices.push(Vertex::with_light_ao(
                            [(x + v[0]) as f32, (y + v[1]) as f32, (z + v[2]) as f32],
                            col,
                            face_light,
                            aos[vi],
                        ));
                    }
                    indices.extend_from_slice(&[
                        base,
                        base + 1,
                        base + 2,
                        base,
                        base + 2,
                        base + 3,
                    ]);
                }
            }
        }
    }
    Mesh::new(vertices, indices)
}

pub fn mesh_chunk_greedy(chunk: &ChunkBlocks, neighbors: &ChunkNeighbors<'_>) -> Mesh {
    mesh_chunk_greedy_lit(chunk, neighbors, None)
}

pub fn mesh_chunk_greedy_lit(
    chunk: &ChunkBlocks,
    neighbors: &ChunkNeighbors<'_>,
    light: Option<ChunkLightView<'_>>,
) -> Mesh {
    let mut vertices: Vec<Vertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for axis in 0..3usize {
        for dir in [-1i32, 1i32] {
            let (u_axis, v_axis) = match axis {
                0 => (2usize, 1usize),
                1 => (0, 2),
                _ => (0, 1),
            };
            let dims = [CHUNK_WIDTH as i32, CHUNK_HEIGHT as i32, CHUNK_DEPTH as i32];
            let u_max = dims[u_axis];
            let v_max = dims[v_axis];
            let axis_max = dims[axis];
            for layer in 0..axis_max {
                let mut mask: Vec<Option<BlockId>> = vec![None; (u_max * v_max) as usize];
                for v in 0..v_max {
                    for u in 0..u_max {
                        let mut pos = [0i32; 3];
                        pos[axis] = layer;
                        pos[u_axis] = u;
                        pos[v_axis] = v;
                        let block = chunk.get(pos[0], pos[1], pos[2]).unwrap_or(BlockId::AIR);
                        if block.is_air() {
                            continue;
                        }
                        let mut npos = pos;
                        npos[axis] += dir;
                        if get_block(chunk, neighbors, npos[0], npos[1], npos[2]).is_air() {
                            mask[(v * u_max + u) as usize] = Some(block);
                        }
                    }
                }
                let mut v = 0i32;
                while v < v_max {
                    let mut u = 0i32;
                    while u < u_max {
                        let Some(block) = mask[(v * u_max + u) as usize] else {
                            u += 1;
                            continue;
                        };
                        let mut width = 1i32;
                        while u + width < u_max
                            && mask[(v * u_max + (u + width)) as usize] == Some(block)
                        {
                            width += 1;
                        }
                        let mut height = 1i32;
                        'outer: while v + height < v_max {
                            for k in 0..width {
                                if mask[((v + height) * u_max + (u + k)) as usize] != Some(block) {
                                    break 'outer;
                                }
                            }
                            height += 1;
                        }
                        emit_greedy_quad(
                            chunk,
                            neighbors,
                            light,
                            &mut vertices,
                            &mut indices,
                            GreedyQuad {
                                axis,
                                dir,
                                layer,
                                u,
                                v,
                                width,
                                height,
                                u_axis,
                                v_axis,
                                block,
                            },
                        );
                        for dv in 0..height {
                            for du in 0..width {
                                mask[((v + dv) * u_max + (u + du)) as usize] = None;
                            }
                        }
                        u += width;
                    }
                    v += 1;
                }
            }
        }
    }
    Mesh::new(vertices, indices)
}

fn face_color_for(axis: usize, dir: i32) -> [u8; 3] {
    match (axis, dir) {
        (0, 1) => [140, 140, 140],
        (0, -1) => [120, 120, 120],
        (1, 1) => [180, 180, 180],
        (1, -1) => [100, 100, 100],
        (2, 1) => [160, 160, 160],
        _ => [130, 130, 130],
    }
}

struct GreedyQuad {
    axis: usize,
    dir: i32,
    layer: i32,
    u: i32,
    v: i32,
    width: i32,
    height: i32,
    u_axis: usize,
    v_axis: usize,
    block: BlockId,
}

fn emit_greedy_quad(
    chunk: &ChunkBlocks,
    neighbors: &ChunkNeighbors<'_>,
    light: Option<ChunkLightView<'_>>,
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
    q: GreedyQuad,
) {
    let mut base = [0.0f32; 3];
    base[q.axis] = if q.dir > 0 {
        (q.layer + 1) as f32
    } else {
        q.layer as f32
    };
    base[q.u_axis] = q.u as f32;
    base[q.v_axis] = q.v as f32;
    let mut du = [0.0f32; 3];
    du[q.u_axis] = q.width as f32;
    let mut dv = [0.0f32; 3];
    dv[q.v_axis] = q.height as f32;
    let p0 = base;
    let p1 = [base[0] + du[0], base[1] + du[1], base[2] + du[2]];
    let p2 = [
        base[0] + du[0] + dv[0],
        base[1] + du[1] + dv[1],
        base[2] + du[2] + dv[2],
    ];
    let p3 = [base[0] + dv[0], base[1] + dv[1], base[2] + dv[2]];
    let color = color_for(q.block, face_color_for(q.axis, q.dir));
    let start = vertices.len() as u32;
    let verts = if q.dir > 0 {
        [p0, p3, p2, p1]
    } else {
        [p0, p1, p2, p3]
    };

    // Sample light from the air cell the face points into (representative for merged quad).
    let mut sample = [0i32; 3];
    sample[q.axis] = q.layer + q.dir;
    sample[q.u_axis] = q.u;
    sample[q.v_axis] = q.v;
    let face_light = sample_light(light, sample[0], sample[1], sample[2]);

    // Baseline: per-vertex AO is computed in naive meshing; greedy keeps AO=1.0
    // to avoid incorrect corner mapping on merged quads (follow-up fidelity work).
    let _ = (chunk, neighbors);
    for p in verts {
        vertices.push(Vertex::with_light_ao(p, color, face_light, 1.0));
    }
    indices.extend_from_slice(&[start, start + 1, start + 2, start, start + 2, start + 3]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_chunk_produces_empty_mesh() {
        let c = ChunkBlocks::new();
        let m = mesh_chunk_naive(&c, &ChunkNeighbors::default());
        assert!(m.vertices.is_empty());
        assert!(m.indices.is_empty());
    }

    #[test]
    fn single_block_produces_six_faces() {
        let mut c = ChunkBlocks::new();
        c.set(1, 1, 1, BlockId(1)).unwrap();
        let m = mesh_chunk_naive(&c, &ChunkNeighbors::default());
        assert_eq!(m.indices.len(), 36);
        assert_eq!(m.vertices.len(), 24);
    }

    #[test]
    fn adjacent_blocks_cull_shared_face() {
        let mut c = ChunkBlocks::new();
        c.set(1, 1, 1, BlockId(1)).unwrap();
        c.set(2, 1, 1, BlockId(1)).unwrap();
        let m = mesh_chunk_naive(&c, &ChunkNeighbors::default());
        assert_eq!(m.indices.len(), 10 * 6);
    }

    #[test]
    fn boundary_culls_against_neighbor_chunk() {
        let mut c = ChunkBlocks::new();
        c.set(0, 1, 1, BlockId(1)).unwrap();
        let mut n = ChunkBlocks::new();
        n.set((CHUNK_WIDTH - 1) as i32, 1, 1, BlockId(2)).unwrap();
        let neighbors = ChunkNeighbors {
            neg_x: Some(&n),
            ..Default::default()
        };
        let m = mesh_chunk_naive(&c, &neighbors);
        assert_eq!(m.indices.len(), 5 * 6);
    }

    #[test]
    fn boundary_without_neighbor_renders_face() {
        let mut c = ChunkBlocks::new();
        c.set(0, 1, 1, BlockId(1)).unwrap();
        let m = mesh_chunk_naive(&c, &ChunkNeighbors::default());
        assert_eq!(m.indices.len(), 6 * 6);
    }

    #[test]
    fn meshing_is_deterministic() {
        let mut c = ChunkBlocks::new();
        c.set(0, 0, 0, BlockId(1)).unwrap();
        c.set(5, 10, 3, BlockId(2)).unwrap();
        c.set(15, 383, 15, BlockId(3)).unwrap();
        let n = ChunkNeighbors::default();
        let a = mesh_chunk_naive(&c, &n);
        let b = mesh_chunk_naive(&c, &n);
        assert_eq!(a, b);
        assert_eq!(a.vertex_bytes(), b.vertex_bytes());
        assert_eq!(a.index_bytes(), b.index_bytes());
    }

    fn visible_faces(chunk: &ChunkBlocks, neighbors: &ChunkNeighbors<'_>) -> usize {
        let mut n = 0usize;
        for y in 0..CHUNK_HEIGHT as i32 {
            for z in 0..CHUNK_DEPTH as i32 {
                for x in 0..CHUNK_WIDTH as i32 {
                    let block = chunk.get(x, y, z).unwrap_or(BlockId::AIR);
                    if block.is_air() {
                        continue;
                    }
                    for face in &FACES {
                        let nx = x + face.normal[0];
                        let ny = y + face.normal[1];
                        let nz = z + face.normal[2];
                        if get_block(chunk, neighbors, nx, ny, nz).is_air() {
                            n += 1;
                        }
                    }
                }
            }
        }
        n
    }

    fn greedy_total_quad_area(mesh: &Mesh) -> i32 {
        let mut area = 0i32;
        for qi in 0..(mesh.indices.len() / 6) {
            let base = qi * 4;
            let p0 = mesh.vertices[base].position;
            let p1 = mesh.vertices[base + 1].position;
            let p3 = mesh.vertices[base + 3].position;
            let w = ((p1[0] - p0[0]).abs() + (p1[1] - p0[1]).abs() + (p1[2] - p0[2]).abs()).round()
                as i32;
            let h = ((p3[0] - p0[0]).abs() + (p3[1] - p0[1]).abs() + (p3[2] - p0[2]).abs()).round()
                as i32;
            area += w * h;
        }
        area
    }

    #[test]
    fn greedy_matches_naive_face_coverage() {
        let mut c = ChunkBlocks::new();
        for x in 0..4 {
            for z in 0..4 {
                c.set(x, 1, z, BlockId(1)).unwrap();
            }
        }
        c.set(1, 2, 1, BlockId(2)).unwrap();
        let n = ChunkNeighbors::default();
        let naive = mesh_chunk_naive(&c, &n);
        let greedy = mesh_chunk_greedy(&c, &n);
        let faces = visible_faces(&c, &n);
        assert_eq!(naive.indices.len() / 6, faces);
        assert_eq!(greedy_total_quad_area(&greedy), faces as i32);
        assert!(greedy.indices.len() <= naive.indices.len());
        assert_eq!(greedy, mesh_chunk_greedy(&c, &n));
    }

    #[test]
    fn greedy_empty_and_single_match() {
        let c = ChunkBlocks::new();
        let n = ChunkNeighbors::default();
        assert!(mesh_chunk_greedy(&c, &n).indices.is_empty());
        let mut c2 = ChunkBlocks::new();
        c2.set(2, 2, 2, BlockId(1)).unwrap();
        let gn = mesh_chunk_greedy(&c2, &n);
        let nn = mesh_chunk_naive(&c2, &n);
        assert_eq!(greedy_total_quad_area(&gn), visible_faces(&c2, &n) as i32);
        assert_eq!(nn.indices.len() / 6, 6);
    }

    #[test]
    fn lit_meshing_samples_neighbor_light_and_ao() {
        let mut c = ChunkBlocks::new();
        c.set(1, 1, 1, BlockId(1)).unwrap();
        // add occluder to create AO on one corner of top face
        c.set(0, 2, 1, BlockId(2)).unwrap();
        let n_cells = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_DEPTH;
        let mut sky = vec![15u8; n_cells];
        let block = vec![0u8; n_cells];
        // darken cell above top face (neighbor in +Y)
        let idx = (2 * CHUNK_DEPTH + 1) * CHUNK_WIDTH + 1;
        sky[idx] = 3;
        let m = mesh_chunk_naive_lit(
            &c,
            &ChunkNeighbors::default(),
            Some(ChunkLightView {
                sky: &sky,
                block: &block,
            }),
        );
        let dark_top = m
            .vertices
            .iter()
            .filter(|v| {
                (v.position[1] - 2.0).abs() < 0.001
                    && v.position[0] >= 1.0
                    && v.position[0] <= 2.0
                    && v.position[2] >= 1.0
                    && v.position[2] <= 2.0
                    && (v.light[0] - 0.2).abs() < 0.001
            })
            .count();
        let ao_top = m
            .vertices
            .iter()
            .filter(|v| {
                (v.position[1] - 2.0).abs() < 0.001
                    && v.position[0] >= 1.0
                    && v.position[0] <= 2.0
                    && v.position[2] >= 1.0
                    && v.position[2] <= 2.0
                    && v.ao < 1.0
            })
            .count();
        assert!(
            dark_top >= 4,
            "expected top face vertices to sample dark light"
        );
        assert!(ao_top >= 1, "expected occluder to reduce AO on top face");
    }
}
