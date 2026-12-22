// An illustrated sunset: color bands, a ringed sun, flat clouds, layered hills.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings as view_bindings,
};

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

fn clouds(p: vec2<f32>) -> f32 {
    return noise(p) * 0.55 + noise(p * 2.1 + 7.0) * 0.28 + noise(p * 4.3 + 19.0) * 0.17;
}

// The same clouds, blended straight behind the player so that the ends of the sky meet.
fn clouds_around(az: f32, off: vec2<f32>) -> f32 {
    let here = clouds(vec2<f32>(az * 3.2, 0.0) + off);
    if abs(az) < 2.5 {
        return here;
    }
    let other = clouds(vec2<f32>((az - sign(az) * 6.2831853) * 3.2, 0.0) + off);
    return mix(here, other, 0.5 * smoothstep(2.5, 3.1415927, abs(az)));
}

// Angular hill outline built from straight-edged facets.
fn ridge(az: f32, scale: f32, seed: f32) -> f32 {
    let x = az * scale + seed;
    let i = floor(x);
    let a = hash(vec2<f32>(i, seed));
    let b = hash(vec2<f32>(i + 1.0, seed));
    return mix(a, b, fract(x));
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let dir = normalize(in.world_position.xyz - view_bindings::view.world_position.xyz);
    let az = atan2(dir.x, -dir.z);
    let el = asin(clamp(dir.y, -1.0, 1.0));
    let t = view_bindings::globals.time;

    // Bands with slightly wavy edges, like layered paper.
    let wave = (noise(vec2<f32>(az * 3.0, 2.0)) - 0.5) * 0.03 * (1.0 - smoothstep(2.5, 3.1, abs(az)));
    let e = el + wave;
    var color = vec3<f32>(1.0, 0.66, 0.36);
    color = mix(color, vec3<f32>(1.0, 0.53, 0.30), smoothstep(0.085, 0.095, e));
    color = mix(color, vec3<f32>(0.93, 0.39, 0.29), smoothstep(0.205, 0.215, e));
    color = mix(color, vec3<f32>(0.72, 0.27, 0.32), smoothstep(0.355, 0.365, e));
    color = mix(color, vec3<f32>(0.42, 0.18, 0.33), smoothstep(0.555, 0.565, e));

    let sun = distance(vec2<f32>(az * cos(el), el), vec2<f32>(-0.20, 0.135));
    color = mix(color, vec3<f32>(1.0, 0.72, 0.42), (1.0 - smoothstep(0.168, 0.170, sun)) * 0.35);
    color = mix(color, vec3<f32>(1.0, 0.80, 0.50), (1.0 - smoothstep(0.118, 0.120, sun)) * 0.5);
    color = mix(color, vec3<f32>(1.0, 0.95, 0.76), 1.0 - smoothstep(0.074, 0.076, sun));

    // Clouds: a lit shape with a darker underside, worked out only where there is one.
    let c = vec2<f32>(t * 0.006 + 40.3, el * 13.0 + 20.7);
    if el > 0.03 {
        let cover = clouds_around(az, c) - 0.10 * smoothstep(0.35, 0.0, el);
        if cover > 0.575 {
            let under = clouds_around(az, c + vec2<f32>(0.10, 0.42));
            let shape = smoothstep(0.575, 0.585, cover) * smoothstep(0.03, 0.07, el);
            let cloud = mix(
                vec3<f32>(0.82, 0.33, 0.34),
                vec3<f32>(1.0, 0.70, 0.50),
                smoothstep(0.50, 0.51, cover * 1.6 - under * 0.8),
            );
            color = mix(color, cloud, shape * 0.9);
        }
    }

    // Hills climb on the right and run out behind. Open sea with a few islands on the left.
    let land = smoothstep(-0.10, 0.55, az) * (1.0 - smoothstep(2.2, 3.0, az));
    let islands = smoothstep(0.62, 0.9, noise(vec2<f32>(az * 5.0, 9.0))) * 0.35;
    let mass = max(land, islands * step(az, 0.0));
    let far = (0.05 + 0.11 * ridge(az, 7.0, 3.0)) * mass;
    let mid = (0.025 + 0.085 * ridge(az, 10.0, 11.0)) * land;
    let near = (0.012 + 0.05 * ridge(az, 15.0, 23.0)) * land;
    color = mix(color, vec3<f32>(0.78, 0.36, 0.36), 1.0 - smoothstep(far, far + 0.0015, el));
    color = mix(color, vec3<f32>(0.52, 0.22, 0.35), (1.0 - smoothstep(mid, mid + 0.0015, el)) * step(0.001, land));
    color = mix(color, vec3<f32>(0.30, 0.13, 0.30), (1.0 - smoothstep(near, near + 0.0015, el)) * step(0.02, land));
    // The very bottom matches the haze that distant ground fades into.
    let near_sun = dot(normalize(dir.xz), vec2<f32>(-0.1987, -0.9801));
    let haze = mix(vec3<f32>(0.86, 0.47, 0.36), vec3<f32>(1.0, 0.63, 0.34), smoothstep(0.2, 0.95, near_sun));
    color = mix(color, haze, 1.0 - smoothstep(-0.004, 0.006, el));

    var out: FragmentOutput;
    out.color = vec4<f32>(color, 1.0);
    return out;
}
