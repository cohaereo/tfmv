use crate::iad::Iad;
use crate::renderer::lightmap::LightmapPacker;
use bytemuck::{Pod, Zeroable};
use glam::{IVec2, Vec2, Vec3, Vec4};
use log::info;
use rusty_source::bsp::lumps::BspFace;
use rusty_source::bsp::Bsp;
use std::ops::Range;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{IndexFormat, VertexAttribute};

#[derive(Default, Pod, Copy, Clone, Zeroable)]
#[repr(C, packed)]
pub struct StaticMapVertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    pub lightmap_uv: Vec2,
    pub color: Vec4,
}

impl StaticMapVertex {
    pub fn new(
        position: Vec3,
        normal: Vec3,
        uv: Vec2,
        lightmap_uv: Vec2,
        color: Vec3,
    ) -> StaticMapVertex {
        StaticMapVertex {
            position,
            normal,
            uv,
            lightmap_uv,
            color: color.extend(1.0),
        }
    }

    pub const ATTRIBUTES: [VertexAttribute; 5] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x2,
        3 => Float32x2,
        4 => Float32x4,
    ];
}

pub const LIGHTMAP_SIZE: u32 = 4096;

pub struct StaticMapGeometry<'a> {
    pub vertex_buffer: wgpu::Buffer,
    pub layout: wgpu::VertexBufferLayout<'a>,
    pub index_buffer: wgpu::Buffer,
    pub faces: Vec<(Range<u32>, BspFace)>,
    index_count: u32,

    pub lightmap_texture: (wgpu::Texture, wgpu::TextureView),
    pub texture_bindgroups: Vec<wgpu::BindGroup>,
}

impl StaticMapGeometry<'_> {
    pub fn new(iad: &Iad, bsp: &Bsp) -> anyhow::Result<Self> {
        info!("Building lightmap");
        let mut lightmap = LightmapPacker::new(LIGHTMAP_SIZE as _);
        let packed_lightmap_rects = lightmap.build_lightmap(bsp)?;
        info!("Built lightmap with {} faces", packed_lightmap_rects.len());

        let lightmap_texture = lightmap.create_texture(iad);

        let mut face_data: Vec<StaticMapVertex> = vec![];
        let mut faces = vec![];
        let mut indices: Vec<u32> = vec![];
        let mut i = 0;
        let model = bsp.models.first().unwrap();
        for (fi, f) in bsp.faces
            [model.first_face as usize..(model.first_face + model.num_faces) as usize]
            .iter()
            .enumerate()
        {
            if f.disp_info != -1 {
                continue;
            }

            let normal = Vec3::from(bsp.planes[f.plane_num as usize].normal);
            let mut face = vec![];
            for i in 0..f.num_edges as usize {
                let edge = bsp.surfedges[f.first_edge as usize + i];
                let e = if edge < 0 {
                    bsp.edges[edge.unsigned_abs() as usize][0] as u32
                } else {
                    bsp.edges[edge.unsigned_abs() as usize][1] as u32
                };
                face.push(e);
                // normals[e as usize] = bsp.planes[f.plane_num as usize].normal;
            }

            let ti = bsp.tex_info[f.tex_info as usize];
            let td = bsp.tex_data[ti.tex_data as usize];
            // let filename = &bsp.texdata_string_table[td.name_index as usize];
            // println!("{filename}");
            let color = Vec3::from([td.reflectivity[0], td.reflectivity[1], td.reflectivity[2]]);

            // First vertex for this face
            let face_data_start = face_data.len();
            for fi in 2..face.len() {
                // indices.push(face[i]);
                // indices.push(face[i - 1]);
                // indices.push(face[0]);

                face_data.push(StaticMapVertex::new(
                    bsp.vertices[face[fi] as usize].into(),
                    normal,
                    Vec2::ZERO,
                    Vec2::ZERO,
                    color,
                ));
                face_data.push(StaticMapVertex::new(
                    bsp.vertices[face[fi - 1] as usize].into(),
                    normal,
                    Vec2::ZERO,
                    Vec2::ZERO,
                    color,
                ));
                face_data.push(StaticMapVertex::new(
                    bsp.vertices[face[0] as usize].into(),
                    normal,
                    Vec2::ZERO,
                    Vec2::ZERO,
                    color,
                ));

                indices.push(i);
                indices.push(i + 1);
                indices.push(i + 2);

                i += 3;
            }

            for v in &mut face_data[face_data_start..] {
                // Texture UV
                {
                    let tu = Vec4::from(ti.texture_vecs[0]);
                    let tv = Vec4::from(ti.texture_vecs[1]);
                    v.uv.x = tu.x * v.position.x + tu.y * v.position.y + tu.z * v.position.z + tu.w;
                    v.uv.y = tv.x * v.position.x + tv.y * v.position.y + tv.z * v.position.z + tv.w;

                    v.uv.x /= td.width as f32;
                    v.uv.y /= td.height as f32;
                }

                // Lightmap UV
                if f.lightmap_data_offset >= 0 {
                    let lu = Vec4::from(ti.lightmap_vecs[0]);
                    let lv = Vec4::from(ti.lightmap_vecs[1]);
                    v.lightmap_uv.x =
                        lu.x * v.position.x + lu.y * v.position.y + lu.z * v.position.z + lu.w;
                    v.lightmap_uv.y =
                        lv.x * v.position.x + lv.y * v.position.y + lv.z * v.position.z + lv.w;

                    let luv_rect = &packed_lightmap_rects[fi];
                    let lrect_offset =
                        IVec2::new(luv_rect.packed_top_left_x, luv_rect.packed_top_left_y)
                            .as_vec2()
                            / Vec2::splat(lightmap.size() as f32);

                    let lrect_scale = IVec2::new(luv_rect.width, luv_rect.height).as_vec2()
                        / Vec2::splat(lightmap.size() as f32);

                    let luv_mins = IVec2::from(f.lightmap_mins).as_vec2();
                    let luv_size = IVec2::from(f.lightmap_size).as_vec2() + Vec2::ONE;
                    v.lightmap_uv =
                        ((v.lightmap_uv - luv_mins) / luv_size) * lrect_scale + lrect_offset;
                } else {
                    v.lightmap_uv = Vec2::ZERO;
                }
            }
            // warn!(
            //     "Can't handle a face with more/less than 4 vertices (has {})",
            //     face.len()
            // );
            // }

            let face_data_end = face_data.len();
            let draw_range = (face_data_start as u32)..(face_data_end as u32);

            faces.push((draw_range, f.clone()));
        }

        let vertex_buffer = iad.create_buffer_init(&BufferInitDescriptor {
            label: Some("Static Map Geometry Vertex Buffer"),
            usage: wgpu::BufferUsages::VERTEX,
            contents: bytemuck::cast_slice(&face_data),
        });

        let index_buffer = iad.create_buffer_init(&BufferInitDescriptor {
            label: Some("Static Map Geometry Index Buffer"),
            usage: wgpu::BufferUsages::INDEX,
            contents: bytemuck::cast_slice(&indices),
        });

        let layout = wgpu::VertexBufferLayout {
            array_stride: size_of::<StaticMapVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &StaticMapVertex::ATTRIBUTES,
        };

        Ok(Self {
            vertex_buffer,
            layout,
            index_buffer,
            faces,
            // faces: bsp.faces.clone(),
            index_count: indices.len() as u32,
            lightmap_texture,
            texture_bindgroups: vec![],
        })
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, bsp: &Bsp) {
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        pass.set_index_buffer(self.index_buffer.slice(..), IndexFormat::Uint32);

        // for f in &self.faces {
        //     let first_edge = f.first_edge as u32;
        //     let last_edge = first_edge + f.num_edges as u32;
        //     pass.draw_indexed(first_edge..last_edge, 0, 0..1)
        // }
        // pass.draw_indexed(0..self.index_count, 0, 0..1);

        for (draw_range, face) in &self.faces {
            let ti = bsp.tex_info[face.tex_info as usize];
            if let Some(texture_bindgroup) = &self.texture_bindgroups.get(ti.tex_data as usize) {
                pass.set_bind_group(1, texture_bindgroup, &[]);
                pass.draw_indexed(draw_range.clone(), 0, 0..1);
            }
        }
    }
}
