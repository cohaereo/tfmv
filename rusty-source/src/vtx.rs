use binrw::{BinRead, BinReaderExt, BinResult, Endian};
use bitflags::bitflags;
use std::io::{Read, Seek, SeekFrom};

#[derive(BinRead, Debug, Copy, Clone)]
#[repr(C, packed)]
pub struct BodyPartHeader {
    pub num_models: u32,
    pub model_offset: u32,
}

#[derive(BinRead, Debug, Copy, Clone)]
#[repr(C, packed)]
pub struct ModelHeader {
    pub num_lods: u32,
    pub lod_offset: u32,
}

#[derive(BinRead, Debug, Copy, Clone)]
#[repr(C, packed)]
pub struct ModelLodHeader {
    pub num_meshes: u32,
    pub mesh_offset: u32,
    pub switch_point: f32,
}

#[derive(BinRead, Debug, Copy, Clone)]
#[repr(C, packed)]
pub struct MeshHeader {
    pub num_stripgroups: u32,
    pub stripgroup_header_offset: u32,
    pub flags: u8,
}

#[derive(BinRead, Debug, Copy, Clone)]
#[repr(C, packed)]
pub struct StripGroupHeader {
    pub num_verts: i32,
    pub vert_offset: i32,
    pub num_indices: i32,
    pub index_offset: i32,
    pub num_strips: i32,
    pub strip_offset: i32,
    pub flags: u8,
    pub num_topology_indices: i32,
    pub topology_offset: i32,
}

#[derive(BinRead, Debug, Copy, Clone)]
#[repr(C, packed)]
pub struct StripHeader {
    pub num_indices: i32,
    pub index_offset: i32,
    pub num_verts: i32,
    pub vert_offset: i32,
    pub num_bones: i16,
    pub flags: StripFlags,
    pub num_bone_state_changes: i32,
    pub bone_state_change_offset: i32,
    pub num_topology_indices: i32,
    pub topology_offset: i32,
}

#[derive(BinRead, Debug, Copy, Clone)]
#[repr(C, packed)]
pub struct VtxVertex {
    pub bone_weight_index: [u8; 3],
    pub num_bones: u8,
    pub orig_mesh_vert_id: u16,
    pub bone_ids: [i8; 3],
}

bitflags! {
    #[derive(Debug, Copy, Clone)]
    pub struct StripFlags: u8 {
        const IS_TRILIST = 0x1;
        const IS_TRISTRIP = 0x2;
    }
}

impl BinRead for StripFlags {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        _args: Self::Args<'_>,
    ) -> BinResult<Self> {
        Ok(StripFlags::from_bits_truncate(
            reader.read_type::<u8>(endian)?,
        ))
    }
}

pub struct VtxData {
    pub header: VtxHeader,
    //   *- Bodyparts
    //   |   *- Models
    //   |   |   *- Lods
    //   |   |   |   *- Meshes
    //   |   |   |   |   *- Stripgroups                   *- Strips
    //   |   |   |   |   |                                |
    pub body_parts:
        Vec<Vec<Vec<Vec<Vec<(StripGroupHeader, Vec<u16>, Vec<VtxVertex>, Vec<StripHeader>)>>>>>,
}

#[derive(BinRead, Debug, Copy, Clone)]
#[repr(C, packed)]
pub struct VtxHeader {
    version: i32,
    vert_cache_size: i32,
    max_bones_per_stip: u16,
    max_bones_per_tri: u16,
    max_bones_per_vert: i32,
    checksum: u32,
    num_lods: i32,
    material_replacement_list_offset: i32,
    num_body_parts: i32,
    body_part_offset: i32,
}

impl VtxData {
    pub fn parse<R: Read + Seek>(input: &mut R) -> anyhow::Result<Self> {
        let header = input.read_ne::<VtxHeader>()?;
        println!("{:?}", header);

        let mut vtx_data = Self {
            header,
            body_parts: Vec::new(),
        };

        // Body parts
        input.seek(SeekFrom::Start(header.body_part_offset as u64))?;
        for _ in 0..header.num_body_parts {
            let save_pos = input.stream_position()?;
            let body_part = input.read_ne::<BodyPartHeader>()?;

            // Models
            input.seek(SeekFrom::Start(save_pos + body_part.model_offset as u64))?;
            let mut models = vec![];
            for _ in 0..body_part.num_models {
                let save_pos = input.stream_position()?;
                let model = input.read_ne::<ModelHeader>()?;
                println!("{:?}", model);

                // LODs
                input.seek(SeekFrom::Start(save_pos + model.lod_offset as u64))?;
                let mut lods = vec![];
                for _ in 0..model.num_lods {
                    let save_pos = input.stream_position()?;
                    let lod = input.read_ne::<ModelLodHeader>()?;
                    println!("\t{:?}", lod);

                    // Meshes
                    input.seek(SeekFrom::Start(save_pos + lod.mesh_offset as u64))?;
                    let mut meshes = vec![];
                    for _ in 0..lod.num_meshes {
                        let save_pos = input.stream_position()?;
                        let mesh = input.read_ne::<MeshHeader>()?;
                        println!("\t\t{:?}", mesh);

                        // Stripgroup
                        input.seek(SeekFrom::Start(
                            save_pos + mesh.stripgroup_header_offset as u64,
                        ))?;

                        let mut stripgroups = vec![];
                        for _ in 0..mesh.num_stripgroups {
                            let save_pos = input.stream_position()?;
                            let stripgroup = input.read_ne::<StripGroupHeader>()?;

                            println!("\t\t\t{:?}", stripgroup);

                            let mut indices = vec![];
                            input
                                .seek(SeekFrom::Start(save_pos + stripgroup.index_offset as u64))?;
                            for _ in 0..stripgroup.num_indices {
                                let index = input.read_ne::<u16>()?;
                                indices.push(index);
                            }

                            let mut vertices = vec![];
                            input
                                .seek(SeekFrom::Start(save_pos + stripgroup.vert_offset as u64))?;
                            for _ in 0..stripgroup.num_verts {
                                let vert = input.read_ne::<VtxVertex>()?;
                                vertices.push(vert);
                            }

                            // Strips
                            input
                                .seek(SeekFrom::Start(save_pos + stripgroup.strip_offset as u64))?;
                            let mut strips = vec![];
                            for _ in 0..stripgroup.num_strips {
                                let save_pos = input.stream_position()?;
                                let strip = input.read_ne::<StripHeader>()?;
                                strips.push(strip);

                                println!("\t\t\t\t{:?}", strip);

                                input.seek(SeekFrom::Start(
                                    save_pos + std::mem::size_of::<StripHeader>() as u64,
                                ))?;
                            }

                            stripgroups.push((stripgroup, indices, vertices, strips));

                            input.seek(SeekFrom::Start(
                                save_pos + std::mem::size_of::<StripGroupHeader>() as u64,
                            ))?;
                        }

                        meshes.push(stripgroups);

                        input.seek(SeekFrom::Start(
                            save_pos + std::mem::size_of::<MeshHeader>() as u64,
                        ))?;
                    }

                    lods.push(meshes);

                    input.seek(SeekFrom::Start(
                        save_pos + std::mem::size_of::<ModelLodHeader>() as u64,
                    ))?;
                }

                models.push(lods);

                input.seek(SeekFrom::Start(
                    save_pos + std::mem::size_of::<ModelHeader>() as u64,
                ))?;
            }

            vtx_data.body_parts.push(models);

            input.seek(SeekFrom::Start(
                save_pos + std::mem::size_of::<BodyPartHeader>() as u64,
            ))?;
        }

        Ok(vtx_data)
    }
}
