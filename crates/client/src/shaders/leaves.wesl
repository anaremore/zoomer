// Bunches of leaves on trees and bushes: how much further towards the light or away from it a place on them looks
// than their few faces do, so that light and shade meet in scallops and not in straight lines.
fn bunches(world: vec3<f32>, distance: f32) -> f32 {
    if distance > 220.0 {
        return 0.0;
    }
    let p = world * 2.3;
    let large = sin(p.x + 1.8 * sin(p.y * 0.9 + p.z * 0.4)) * sin(p.y * 1.4 + 1.6 * sin(p.z * 0.8 + p.x * 0.3)) + 0.6 * sin(p.z * 1.1 + 1.7 * sin(p.x * 0.7));
    var small = 0.0;
    if distance < 60.0 {
        let q = world * 6.1;
        small = sin(q.x + 2.1 * sin(q.y * 0.8)) * sin(q.z + 1.9 * sin(q.x * 0.7 + q.y)) * (1.0 - smoothstep(25.0, 60.0, distance));
    }
    return (large * 0.22 + small * 0.20) * (1.0 - smoothstep(90.0, 220.0, distance));
}
