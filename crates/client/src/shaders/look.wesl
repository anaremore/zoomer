// How a course looks: its light, haze and sky. The same as `art::Palette`, where every
// field is explained. Colors are linear.
struct Palette {
    sun: vec4<f32>,
    haze: vec4<f32>,
    haze_sun: vec4<f32>,
    light: vec4<f32>,
    shade: vec4<f32>,
    deep: vec4<f32>,
    bounce: vec4<f32>,
    leaf_shade: vec4<f32>,
    leaf_deep: vec4<f32>,
    leaf_glow: vec4<f32>,
    rim: vec4<f32>,
    shine: vec4<f32>,
    gloss: vec4<f32>,
    foam: vec4<f32>,
    glitter: vec4<f32>,
    bands: array<vec4<f32>, 5>,
    disc: vec4<f32>,
    rings: array<vec4<f32>, 3>,
    cloud: vec4<f32>,
    cloud_under: vec4<f32>,
    hills: array<vec4<f32>, 3>,
    land: vec4<f32>,
    windows: vec4<f32>,
    wet: vec4<f32>,
    rain: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> look: Palette;

// Distant things take the color of the sky behind them: one color near the sun, another
// away from it. The sky ends in the same colors at the horizon.
fn haze_color(dir: vec3<f32>) -> vec3<f32> {
    let near_sun = dot(normalize(dir.xz), normalize(look.sun.xz));
    return mix(look.haze.rgb, look.haze_sun.rgb, smoothstep(0.2, 0.95, near_sun));
}
