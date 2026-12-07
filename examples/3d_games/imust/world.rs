use frglib::gpu::glam::Vec3;
use frglib::gpu::Renderer3D;
use frglib::Color;

pub fn draw_room(renderer: &mut Renderer3D) {
    let floor_color = Color::rgb(55, 55, 60);
    let wall_color = Color::rgb(70, 72, 78);
    let ceil_color = Color::rgb(45, 45, 50);

    // Room dimensions
    let w = 10.0;
    let d = 12.0;
    let h = 3.2;

    // Floor
    renderer.draw_cube(Vec3::new(0.0, -0.1, 0.0), Vec3::new(w, 0.2, d), floor_color);
    // Ceiling
    renderer.draw_cube(Vec3::new(0.0, h + 0.1, 0.0), Vec3::new(w, 0.2, d), ceil_color);

    // Walls
    renderer.draw_cube(Vec3::new(0.0, h * 0.5, -d * 0.5), Vec3::new(w, h, 0.2), wall_color); // back
    renderer.draw_cube(Vec3::new(0.0, h * 0.5, d * 0.5), Vec3::new(w, h, 0.2), wall_color);  // front
    renderer.draw_cube(Vec3::new(-w * 0.5, h * 0.5, 0.0), Vec3::new(0.2, h, d), wall_color); // left
    renderer.draw_cube(Vec3::new(w * 0.5, h * 0.5, 0.0), Vec3::new(0.2, h, d), wall_color);  // right

    // Some props to make the flashlight visible.
    renderer.draw_cube(Vec3::new(-2.0, 0.5, -3.0), Vec3::new(1.2, 1.0, 1.2), Color::rgb(90, 60, 45)); // crate
    renderer.draw_cube(Vec3::new(2.2, 0.75, -2.5), Vec3::new(1.0, 1.5, 1.0), Color::rgb(60, 70, 90)); // cabinet
    renderer.draw_cube(Vec3::new(0.0, 0.4, -4.0), Vec3::new(2.4, 0.8, 0.8), Color::rgb(75, 55, 40)); // table

    // Small objects on table
    renderer.draw_cube(Vec3::new(-0.6, 0.95, -4.0), Vec3::new(0.25, 0.3, 0.25), Color::rgb(180, 40, 40));
    renderer.draw_cube(Vec3::new(0.5, 0.9, -4.1), Vec3::new(0.3, 0.2, 0.3), Color::rgb(40, 120, 180));

    // A column
    renderer.draw_cube(Vec3::new(3.0, 1.6, 2.5), Vec3::new(0.8, 3.2, 0.8), Color::rgb(85, 85, 90));

    // Back wall markers
    renderer.draw_cube(Vec3::new(-2.5, 1.6, -5.8), Vec3::new(0.8, 0.8, 0.1), Color::rgb(120, 35, 35));
    renderer.draw_cube(Vec3::new(2.5, 1.6, -5.8), Vec3::new(0.8, 0.8, 0.1), Color::rgb(35, 90, 120));
}
