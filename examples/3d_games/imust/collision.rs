use frglib::gpu::glam::{Mat4, Vec2, Vec3};
use frglib::gpu::GltfModel;

#[derive(Clone, Copy)]
pub struct WallSeg {
    pub a: Vec2,
    pub b: Vec2,
}

pub fn collect_walls(model: &GltfModel, model_transform: Mat4) -> Vec<WallSeg> {
    let mut walls = Vec::new();

    for inst in &model.instances {
        let world = model_transform * inst.transform;
        let prim = &model.primitives[inst.primitive];
        let mesh = &prim.mesh;

        let positions: Vec<Vec3> = mesh
            .vertices
            .iter()
            .map(|v| world.transform_point3(Vec3::from(v.position)))
            .collect();
        let indices: Vec<u32> = if mesh.indices.is_empty() {
            (0..positions.len() as u32).collect()
        } else {
            mesh.indices.clone()
        };

        for tri in indices.chunks_exact(3) {
            let p0 = positions[tri[0] as usize];
            let p1 = positions[tri[1] as usize];
            let p2 = positions[tri[2] as usize];
            let n = (p1 - p0).cross(p2 - p0);
            let len = n.length();
            if len < 1e-6 {
                continue;
            }
            let n = n / len;
            // Vertical-ish surfaces act as walls.
            if n.y.abs() < 0.45 {
                // Add triangle edges projected to XZ. Use the two longest-ish edges.
                push_edge(&mut walls, p0, p1);
                push_edge(&mut walls, p1, p2);
                push_edge(&mut walls, p2, p0);
            }
        }
    }

    walls
}

fn push_edge(walls: &mut Vec<WallSeg>, p0: Vec3, p1: Vec3) {
    let a = Vec2::new(p0.x, p0.z);
    let b = Vec2::new(p1.x, p1.z);
    if a.distance_squared(b) < 0.0001 {
        return;
    }
    walls.push(WallSeg { a, b });
}

pub fn resolve_move(pos: Vec3, desired: Vec3, walls: &[WallSeg], radius: f32) -> Vec3 {
    let mut p = Vec2::new(desired.x, desired.z);
    let start = Vec2::new(pos.x, pos.z);

    // A couple of iterations helps corner cases.
    for _ in 0..4 {
        for wall in walls {
            let closest = closest_point_on_segment(p, wall.a, wall.b);
            let diff = p - closest;
            let dist_sq = diff.length_squared();
            let r = radius;
            if dist_sq < r * r {
                let dist = dist_sq.sqrt();
                if dist > 1e-5 {
                    p = closest + diff / dist * r;
                } else {
                    // Inside/too close: push out using wall normal.
                    let seg = wall.b - wall.a;
                    let mut n = Vec2::new(-seg.y, seg.x);
                    let nlen = n.length();
                    if nlen < 1e-6 { continue; }
                    n /= nlen;
                    // Keep same side as movement started from when possible.
                    let start_side = (start - closest).dot(n);
                    if start_side < 0.0 { n = -n; }
                    p = closest + n * r;
                }
            }
        }
    }

    Vec3::new(p.x, desired.y, p.y)
}

fn closest_point_on_segment(p: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    a + ab * t
}
