// Where the joints of a crowd are in this picture, as `crowd.wesl` has worked it out.

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<storage, read> joints: array<mat3x4<f32>>;

/// As in `crowd.wesl`.
const JOINTS: u32 = 19u;

/// The joint that a corner hangs from. `whose` is the number of the person and of the joint.
fn joint_of(whose: vec2<f32>) -> mat3x4<f32> {
    return joints[u32(whose.x + 0.5) * JOINTS + u32(whose.y + 0.5)];
}

/// Which way a corner faces. Heads are of several sizes, and the light of a phone has none at all for most of the time.
fn faces(joint: mat3x4<f32>, normal: vec3<f32>) -> vec3<f32> {
    let n = vec4<f32>(normal, 0.0) * joint;
    return n / max(length(n), 1e-6);
}
