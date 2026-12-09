//! Spike: can truck build a box, subtract nothing, and tessellate to triangles?

use truck_meshalgo::tessellation::*;
use truck_modeling::*;

fn main() {
    let pts = [
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(20.0, 0.0, 0.0),
        Point3::new(20.0, 12.0, 0.0),
        Point3::new(0.0, 12.0, 0.0),
    ];
    let vs: Vec<Vertex> = pts.iter().map(|p| builder::vertex(*p)).collect();
    let edges: Vec<Edge> = (0..4).map(|i| builder::line(&vs[i], &vs[(i + 1) % 4])).collect();
    let wire: Wire = edges.into_iter().collect();
    let face = builder::try_attach_plane(&[wire]).expect("planar face");
    let solid = builder::tsweep(&face, Vector3::new(0.0, 0.0, 5.0));
    let mesh = solid.triangulation(0.05).to_polygon();
    println!("triangles: {}", mesh.tri_faces().len());
}
