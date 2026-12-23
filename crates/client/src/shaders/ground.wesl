// What is drawn on the ground of every course: worn patches and grit on roads, tufts in the grass, ripples in
// sand and dirt. Which of them it is follows from the color. It is worked out from the place in the world, so
// it needs no pictures and never repeats, and each mark fades before it gets too small and would flicker.
import bevy_pbr::render::mesh_view_bindings::view;

fn chance(p: vec2<f32>) -> f32 {
    // Far down the road sums get too large for the digits there are.
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let d = dot(q, q.yx + 33.33);
    return fract((q.x + d) * (q.y + d) * 17.17);
}

// The four corners at once, as this runs for most of the picture.
fn soft(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let x = fract((i.x + vec4<f32>(0.0, 1.0, 0.0, 1.0)) * 0.1031);
    let y = fract((i.y + vec4<f32>(0.0, 0.0, 1.0, 1.0)) * 0.1030);
    let d = x * (y + 33.33) + y * (x + 33.33);
    let four = fract((x + d) * (y + d) * 17.17);
    let two = mix(four.xz, four.yw, u.x);
    return mix(two.x, two.y, u.y);
}

// A few blades that stand up for whoever looks: they lie on the ground, but away from the eye and
// stretched as much as the low view squeezes them. More than 0 is light, less is dark.
fn tuft(p: vec2<f32>, from_eye: vec2<f32>, high: f32, pixel: f32) -> f32 {
    const CELL: f32 = 1.15;
    let cell = floor(p / CELL);
    let pick = chance(cell + 41.0);
    if pick < 0.42 {
        return 0.0;
    }
    let away = length(from_eye);
    let way = from_eye / max(away, 0.01);
    let long = clamp((0.10 + 0.13 * chance(cell + 7.0)) * away / max(high, 0.3), 0.12, 0.62);
    let root = (cell + 0.5) * CELL + (vec2<f32>(chance(cell + 3.0), chance(cell + 5.0)) - 0.5) * 0.35 - way * long * 0.5;
    let off = p - root;
    let up = dot(off, way) / long;
    if up < 0.0 || up > 1.0 {
        return 0.0;
    }
    let side = off.x * way.y - off.y * way.x;
    var most = 0.0;
    for (var i = -1; i <= 1; i++) {
        let lean = f32(i) * 0.085 + 0.03 * sin(pick * 90.0 + f32(i));
        let wide = 0.030 * (1.0 - up);
        most = max(most, 1.0 - smoothstep(wide, wide + pixel, abs(side - lean * (0.25 + up * up * 0.9) )));
    }
    return most * select(-1.0, 1.0, pick > 0.72);
}

// Stones and grit: a dot in some squares of a grid. More than 0 is light, less is dark.
fn grit(p: vec2<f32>, cell: f32, size: f32, pixel: f32) -> f32 {
    let at = floor(p / cell);
    let pick = chance(at);
    if pick < 0.45 {
        return 0.0;
    }
    let middle = 0.2 + 0.6 * vec2<f32>(chance(at + 11.0), chance(at + 23.0));
    let r = size * (0.4 + 0.6 * fract(pick * 7.0));
    let d = length((fract(p / cell) - middle) * cell);
    return (1.0 - smoothstep(r - pixel, r + pixel, d)) * select(-1.0, 1.0, pick > 0.75);
}

fn drawn(base: vec3<f32>, world: vec3<f32>, up: vec3<f32>, eye: vec3<f32>, distance: f32) -> vec3<f32> {
    let p = world.xz;
    // How large a pixel is there, across the view and along it.
    let pixel = distance * 2.0 / (view.clip_from_view[1][1] * view.viewport.w);
    let stretched = pixel / max(dot(up, eye), 0.02);
    let bright = dot(base, vec3<f32>(0.21, 0.72, 0.07));
    if stretched > 5.0 {
        return base;
    }
    // Patches of two tones with an edge like cut paper.
    let warp = 0.5 + 0.25 * (sin(p.x * 0.83 + 1.9 * sin(p.y * 0.57)) + sin(p.y * 0.71 + 1.6 * sin(p.x * 0.49)));
    let broad = soft(p * vec2<f32>(0.17, 0.11)) * 0.72 + warp * 0.28;
    let blur = 0.012 + stretched * 0.10;
    let there = 1.0 - smoothstep(1.5, 5.0, stretched);
    let pale = smoothstep(0.60 - blur, 0.60 + blur, broad) * there;
    let dull = (1.0 - smoothstep(0.36 - blur, 0.36 + blur, broad)) * there;
    let fine = 1.0 - smoothstep(0.05, 0.30, stretched);

    if base.g > base.r * 0.72 && base.b < base.g * 0.35 {
        // Grass.
        var color = base * (1.0 + 0.20 * pale - 0.18 * dull);
        let near = 1.0 - smoothstep(0.028, 0.075, pixel);
        if near > 0.0 {
            let blade = tuft(p, -eye.xz * distance, eye.y * distance, pixel) * near;
            color = mix(color, base * vec3<f32>(1.42, 1.40, 1.25), max(blade, 0.0) * 0.75);
            color = mix(color, base * vec3<f32>(0.58, 0.68, 0.80), max(-blade, 0.0) * 0.75);
        }
        return color;
    }
    if base.r > base.b * 1.55 {
        // Sand and dirt: ripples, broken up, and pebbles.
        let across = p.y * 1.9 + 2.2 * soft(p * 0.32) + 0.5 * p.x;
        let seen = 1.0 - smoothstep(0.10, 0.32, stretched);
        let ripple = smoothstep(0.80, 0.80 + stretched * 1.9 + 0.03, abs(fract(across) - 0.5) * 2.0) * step(0.46, warp) * seen;
        var stone = 0.0;
        if fine > 0.0 {
            stone = grit(p, 0.62, 0.055, max(stretched * 0.5, 0.004)) * fine;
        }
        return base * (1.0 + 0.09 * pale - 0.10 * dull - 0.13 * ripple + 0.24 * stone);
    }
    // Asphalt and the like. The brighter it is, the less there is on it: snow and paint stay clean.
    let calm = 1.0 - smoothstep(0.18, 0.55, bright);
    var stone = 0.0;
    if calm * fine > 0.0 {
        stone = grit(p, 0.55, 0.055, max(stretched * 0.5, 0.003)) * fine + 0.6 * grit(p + 7.7, 0.21, 0.016, max(stretched * 0.5, 0.003)) * fine;
    }
    return base * (1.0 + calm * (0.20 * pale - 0.17 * dull + 0.55 * stone));
}
