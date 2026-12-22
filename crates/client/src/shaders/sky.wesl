// An illustrated sky: color bands, a ringed sun or moon, stars, flat clouds, layered
// hills and a skyline. All of its colors belong to the course, see `look.wesl`.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings as view_bindings,
};
import zoomer::shaders::look::{look, haze_color};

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
    var color = look.bands[0].rgb;
    for (var i = 1; i < 5; i++) {
        color = mix(color, look.bands[i].rgb, smoothstep(look.bands[i].a, look.bands[i].a + 0.01, e));
    }

    if look.disc.a > 0.0 && el > 0.05 {
        // Stars, one to a square at most, a few of them larger.
        let at = vec2<f32>(az * cos(el), el) * 46.0;
        let pick = hash(floor(at));
        let spot = 0.25 + 0.5 * vec2<f32>(hash(floor(at) + 31.0), hash(floor(at) + 57.0));
        let size = 0.022 + 0.05 * hash(floor(at) + 83.0) * step(0.97, pick);
        let star = step(1.0 - look.disc.a, pick) * (1.0 - smoothstep(size, size + 0.02, distance(fract(at), spot)));
        color = mix(color, look.rings[2].rgb, star * smoothstep(0.05, 0.4, el));
    }

    let sun = distance(vec2<f32>(az * cos(el), el), look.disc.xy) / look.disc.z;
    color = mix(color, look.rings[0].rgb, (1.0 - smoothstep(0.168, 0.170, sun)) * look.rings[0].a);
    color = mix(color, look.rings[1].rgb, (1.0 - smoothstep(0.118, 0.120, sun)) * look.rings[1].a);
    color = mix(color, look.rings[2].rgb, (1.0 - smoothstep(0.074, 0.076, sun)) * look.rings[2].a);

    // Clouds: a lit shape with a darker underside, worked out only where there is one.
    let c = vec2<f32>(t * 0.006 + 40.3, el * 13.0 + 20.7);
    if el > 0.03 {
        let cover = clouds_around(az, c) - 0.10 * smoothstep(0.35, 0.0, el) + look.cloud_under.a;
        if cover > 0.575 {
            let under = clouds_around(az, c + vec2<f32>(0.10, 0.42)) + look.cloud_under.a;
            let shape = smoothstep(0.575, 0.585, cover) * smoothstep(0.03, 0.07, el);
            let cloud = mix(
                look.cloud_under.rgb,
                look.cloud.rgb,
                smoothstep(0.50, 0.51, cover * 1.6 - under * 0.8),
            );
            color = mix(color, cloud, shape * look.cloud.a);
        }
    }

    // Hills climb on one side and run out behind. Open sea with a few islands on the other.
    let way = select(1.0, -1.0, look.land.x > look.land.y);
    let land = smoothstep(look.land.x * way, look.land.y * way, az * way) * (1.0 - smoothstep(2.2, 3.0, az * way));
    let islands = smoothstep(0.62, 0.9, noise(vec2<f32>(az * 5.0, 9.0))) * look.land.z;
    let mass = max(land, islands * step(az * way, 0.0));
    let far = (0.05 + 0.11 * ridge(az, 7.0, 3.0)) * mass * look.hills[0].a;
    let mid = (0.025 + 0.085 * ridge(az, 10.0, 11.0)) * land * look.hills[1].a;
    let near = (0.012 + 0.05 * ridge(az, 15.0, 23.0)) * land * look.hills[2].a;
    color = mix(color, look.hills[0].rgb, 1.0 - smoothstep(far, far + 0.0015, el));
    color = mix(color, look.hills[1].rgb, (1.0 - smoothstep(mid, mid + 0.0015, el)) * step(0.001, land));
    if look.land.a > 0.0 && el < 0.32 {
        // A skyline: two rows of towers with their lights on.
        for (var row = 0; row < 2; row++) {
            let wide = 0.050 - 0.014 * f32(row);
            let x = az / wide + f32(row) * 7.3;
            let tower = floor(x);
            let r = hash(vec2<f32>(tower, 3.0 + f32(row)));
            let inside = step(0.06 * r, fract(x)) * step(fract(x), 0.86 + 0.14 * r);
            let high = look.land.a * (0.035 + 0.15 * r * r + 0.03 * noise(vec2<f32>(az * 2.0, 4.0))) * (1.15 - 0.45 * f32(row));
            let wall = inside * step(el, high);
            color = mix(color, look.hills[1 + row].rgb, wall);
            let grid = vec2<f32>(fract(x) * 7.0, el / 0.0062);
            let pane = step(0.25, fract(grid.x)) * step(0.4, fract(grid.y));
            let on = step(1.0 - look.windows.a, hash(floor(grid) + tower * 13.7 + f32(row) * 5.0));
            color = mix(color, look.windows.rgb, wall * pane * on * smoothstep(0.004, 0.03, el) * (0.45 + 0.3 * f32(row)));
        }
    }
    color = mix(color, look.hills[2].rgb, (1.0 - smoothstep(near, near + 0.0015, el)) * step(0.02, land));
    // The very bottom matches the haze that distant ground fades into.
    color = mix(color, haze_color(dir), 1.0 - smoothstep(-0.004, 0.006, el));

    var out: FragmentOutput;
    out.color = vec4<f32>(color, 1.0);
    return out;
}
