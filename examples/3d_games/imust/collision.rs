use frglib::gpu::glam::{Mat4, Vec2, Vec3};
use frglib::gpu::GltfModel;

/// Отрезок стены в плоскости XZ (для простой коллизии игрока).
#[derive(Clone, Copy, Debug)]
pub struct WallSeg {
    pub a: Vec2,
    pub b: Vec2,
}

/// Собирает wall-сегменты из GLB-карты.
/// Берём вертикальные поверхности (по нормали) и проецируем рёбра треугольников на XZ.
pub fn collect_walls(model: &GltfModel, model_transform: Mat4) -> Vec<WallSeg> {
    let mut walls = Vec::new();

    for instance in &model.instances {
        let world = model_transform * instance.transform;
        let primitive = &model.primitives[instance.primitive];
        let mesh = &primitive.mesh;

        let positions: Vec<Vec3> = mesh
            .vertices
            .iter()
            .map(|v| world.transform_point3(Vec3::from(v.position)))
            .collect();

        let indices: &[u32] = &mesh.indices;
        let triangle_indices: Vec<u32> = if indices.is_empty() {
            (0..positions.len() as u32).collect()
        } else {
            indices.to_vec()
        };

        for tri in triangle_indices.chunks_exact(3) {
            let p0 = positions[tri[0] as usize];
            let p1 = positions[tri[1] as usize];
            let p2 = positions[tri[2] as usize];

            let normal = (p1 - p0).cross(p2 - p0);
            let normal_len = normal.length();
            if normal_len < 1e-6 {
                continue;
            }

            // Вертикальные поверхности считаем стенами.
            let normal = normal / normal_len;
            if normal.y.abs() < 0.45 {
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

/// Двигает игрока как круг в XZ и выталкивает из стен.
pub fn resolve_move(current: Vec3, desired: Vec3, walls: &[WallSeg], radius: f32) -> Vec3 {
    let mut p = Vec2::new(desired.x, desired.z);
    let start = Vec2::new(current.x, current.z);

    // Несколько итераций помогают в углах.
    for _ in 0..4 {
        for wall in walls {
            let closest = closest_point_on_segment(p, wall.a, wall.b);
            let offset = p - closest;
            let dist_sq = offset.length_squared();

            if dist_sq >= radius * radius {
                continue;
            }

            let dist = dist_sq.sqrt();
            if dist > 1e-5 {
                p = closest + offset / dist * radius;
                continue;
            }

            // Точка почти на стене: выталкиваем по нормали сегмента.
            let seg = wall.b - wall.a;
            let mut normal = Vec2::new(-seg.y, seg.x);
            let len = normal.length();
            if len < 1e-6 {
                continue;
            }
            normal /= len;

            let start_side = (start - closest).dot(normal);
            if start_side < 0.0 {
                normal = -normal;
            }
            p = closest + normal * radius;
        }
    }

    Vec3::new(p.x, desired.y, p.y)
}

fn closest_point_on_segment(p: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let ab = b - a;
    let denom = ab.length_squared();
    if denom <= 1e-6 {
        return a;
    }
    let t = ((p - a).dot(ab) / denom).clamp(0.0, 1.0);
    a + ab * t
}
