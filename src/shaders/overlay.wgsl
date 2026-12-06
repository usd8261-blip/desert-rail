@group(0) @binding(0) var overlay: texture_2d<f32>;

@vertex
fn full_screen(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vertex << 1u) & 2u);
    let y = f32(vertex & 2u);
    return vec4<f32>(vec2<f32>(x, y) * 2.0 - 1.0, 0.0, 1.0);
}

fn read_overlay(position: vec4<f32>) -> vec3<f32> {
    let color = textureLoad(overlay, vec2<i32>(position.xy), 0).rgb;
    if all(color == vec3<f32>(0.0)) { discard; }
    return color;
}

@fragment
fn draw_unorm(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(read_overlay(position), 1.0);
}

@fragment
fn draw_srgb(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let color = read_overlay(position);
    let linear = select(color / 12.92, pow((color + 0.055) / 1.055, vec3<f32>(2.4)), color > vec3<f32>(0.04045));
    return vec4<f32>(linear, 1.0);
}
