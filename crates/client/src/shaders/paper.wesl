// The shapes of drawn smoke, glints and sparks, for `puffs.wesl` and its prepass: flat pieces of
// paper that turn towards the camera. A corner has the middle of its piece as its position and its
// own way out as uv. The second uv is what it is times two plus its age from 0 to 1, and a number
// to tell it from others.
import bevy_pbr::render::mesh_view_bindings::view;

struct Paper {
    @builtin(position) @invariant position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) what: vec2<f32>,
    @location(3) color: vec4<f32>,
}

fn unfold(middle: vec3<f32>, way: vec2<f32>, what: vec2<f32>, color: vec4<f32>) -> Paper {
    var out: Paper;
    let turn = vec2<f32>(cos(what.y), sin(what.y));
    let to = vec2<f32>(way.x * turn.x - way.y * turn.y, way.x * turn.y + way.y * turn.x);
    out.world = middle + view.world_from_view[0].xyz * to.x + view.world_from_view[1].xyz * to.y;
    out.uv = sign(way);
    out.what = what;
    out.color = color;
    out.position = view.clip_from_world * vec4<f32>(out.world, 1.0);
    return out;
}

// How far inside a cloud of six balls this is.
fn cloud(p: vec2<f32>, seed: f32) -> f32 {
    var most = 0.50 - length(p);
    for (var i = 0; i < 5; i++) {
        let a = f32(i) * 1.2566 + seed;
        let r = 0.27 + 0.13 * fract(sin(seed * 7.1 + f32(i) * 3.7) * 43.7);
        most = max(most, r - length(p - vec2<f32>(cos(a), sin(a)) * 0.50));
    }
    return most;
}

// How far out on a gleam this is, 1 at its edge: two long rays, two shorter ones and four stubs between them.
fn gleam(p: vec2<f32>) -> f32 {
    let a = abs(p) + 0.0001;
    let b = abs(vec2<f32>(p.x + p.y, p.x - p.y)) * 0.7071 + 0.0001;
    let long = pow(a.x * 1.55, 0.44) + pow(a.y, 0.44);
    let short = (pow(b.x, 0.5) + pow(b.y, 0.5)) * 1.55;
    return min(long, short);
}

fn kind_of(in: Paper) -> f32 {
    return floor(in.what.x * 0.5);
}

fn age_of(in: Paper) -> f32 {
    return in.what.x - kind_of(in) * 2.0;
}

// Whether there is paper here. What can be seen through has printed holes in it.
fn is_paper(in: Paper) -> bool {
    let kind = kind_of(in);
    var open = 1.0 - in.color.a;
    if kind < 0.5 {
        let deep = cloud(in.uv, in.what.y);
        if deep < 0.0 {
            return false;
        }
        // It opens from the edge inwards, and is gone.
        open = max(open, smoothstep(0.30, 1.0, age_of(in)) * 1.3 - deep * 0.9);
    } else if kind < 1.5 {
        // Four points.
        if pow(abs(in.uv.x) + 0.0001, 0.5) + pow(abs(in.uv.y) + 0.0001, 0.5) > 0.97 {
            return false;
        }
    } else if kind > 2.5 {
        if gleam(in.uv) > 0.97 {
            return false;
        }
    } else if abs(in.uv.x) * 1.15 + abs(in.uv.y) > 0.97 {
        return false;
    }
    let size = max(view.viewport.w / 270.0, 3.0);
    let p = vec2<f32>(in.position.x + in.position.y, in.position.x - in.position.y) * 0.7071 / size;
    // More than 0.78 of it can't be covered with holes that don't touch.
    let r = sqrt(clamp(open, 0.0, 1.0)) * 0.72;
    return length(fract(p) - 0.5) >= r - 0.02;
}
