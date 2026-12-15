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

// GDI marks the empty parts of a menu with a reserved background colour.
fn opacity(color:vec3<f32>,p:vec4<f32>)->f32{
    let rgb=vec3<u32>(round(color*255.0));
    if all(rgb==vec3<u32>(9u,18u,28u)){
        let uv=p.xy/vec2<f32>(textureDimensions(overlay));
        return max(0.99-0.98*smoothstep(0.08,0.69,uv.x),0.60*smoothstep(0.68,1.0,uv.y));
    }
    if all(rgb==vec3<u32>(7u,14u,21u)){return 0.62;}
    if all(rgb==vec3<u32>(16u,25u,34u)){return 0.94;}
    return 1.0;
}
@fragment
fn draw_unorm(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let c=read_overlay(position);
    return vec4<f32>(c,opacity(c,position));
}

@fragment
fn draw_srgb(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let color = read_overlay(position);
    let linear = select(color / 12.92, pow((color + 0.055) / 1.055, vec3<f32>(2.4)), color > vec3<f32>(0.04045));
    return vec4<f32>(linear, opacity(color,position));
}
