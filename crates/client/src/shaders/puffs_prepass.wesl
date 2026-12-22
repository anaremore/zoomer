// Where there is smoke, for whatever needs to know that. It counts as not moving in the picture,
// so that motion blur leaves its drawn edges alone.
import zoomer::shaders::paper::{Paper, is_paper, unfold};

@vertex
fn vertex(
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) what: vec2<f32>,
    @location(7) color: vec4<f32>,
) -> Paper {
    return unfold(position, uv, what, color);
}

@if(MOTION_VECTOR_PREPASS)
struct Moved {
    @location(1) motion: vec2<f32>,
}

@if(MOTION_VECTOR_PREPASS)
@fragment
fn fragment(in: Paper) -> Moved {
    if !is_paper(in) {
        discard;
    }
    return Moved(vec2<f32>(0.0));
}

@if(!MOTION_VECTOR_PREPASS)
@fragment
fn fragment(in: Paper) {
    if !is_paper(in) {
        discard;
    }
}
