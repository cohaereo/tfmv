struct VertexOutput {
    @location(0) texcoord: vec2<f32>,
    @location(1) lightmap_texcoord: vec2<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) color: vec4<f32>,
    @builtin(position) position: vec4<f32>,
};

struct PushConstants {
    view: mat4x4<f32>
}
var<push_constant> pc: PushConstants;

@vertex
fn vs_main(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) texcoord: vec2<f32>,
    @location(3) lightmap_texcoord: vec2<f32>,
    @location(4) color: vec4<f32>,
) -> VertexOutput {
    var result: VertexOutput;
    result.texcoord = texcoord;
    result.lightmap_texcoord = lightmap_texcoord;
    result.normal = normal * 0.5 + 0.5;
    result.color = color;
    result.position = pc.view * vec4<f32>(position, 1.0);
    return result;
}

@group(0)
@binding(0)
var r_lightmap: texture_2d<f32>;
@group(0)
@binding(1)
var r_lightmap_sampler: sampler;

@group(1)
@binding(0)
var r_texture: texture_2d<f32>;
@group(1)
@binding(1)
var r_texture_sampler: sampler;

@fragment
fn fs_main(vertex: VertexOutput) -> @location(0) vec4<f32> {
    let lightmap = textureSample(r_lightmap, r_lightmap_sampler, vertex.lightmap_texcoord);
    let tex = textureSample(r_texture, r_texture_sampler, vertex.texcoord);
    return vec4(lightmap.xyz, 1.0) * vec4(tex.xyz, 1.0);
//    return textureSample(r_lightmap, r_lightmap_sampler, vertex.lightmap_texcoord) * vertex.color * 2.0;
//    var c = saturate(dot(vertex.normal, vec3<f32>(0.0, 1.0, 0.0))) * 0.9 + 0.1;
//    return vec4(c, c, c, 1.0);
//    var c = fract(vertex.tex_coord * 0.25);
//    if c.x < 0.05 || c.y < 0.05 {
//        return vertex.color * vec4(0.5, 0.5, 0.5, 1.0);
//    } else {
//        return vertex.color;
//    }
//return vec4(fract(abs(vertex.lightmap_texcoord * 100.0)), 0.0, 1.0);
}