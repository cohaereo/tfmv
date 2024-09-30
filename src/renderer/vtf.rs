use anyhow::Context;
use binrw::BinReaderExt;
use rusty_source::vtf::{VtfHeader, VtfTextureFormat};
use std::fmt::Debug;
use std::io::{Read, Seek, SeekFrom};

pub fn load_vtf_data<R: Read + Seek>(
    c: &mut R,
) -> anyhow::Result<(Vec<u8>, wgpu::TextureFormat, u32, u32)> {
    let vtf: VtfHeader = c.read_le()?;
    let offset = vtf
        .calculate_data_offset(0)
        .context("Missing high-res image")?;
    let fmt = vtf.high_res_image_format;
    let mut data = vec![0; fmt.data_size(vtf.width as _, vtf.height as _, 1) as usize];
    c.seek(SeekFrom::Start(offset as u64))?;
    c.read_exact(&mut data)?;

    Ok((
        data,
        vtf_texture_format_to_wgpu(fmt).context("Failed to convert VTF image format to WGPU")?,
        vtf.width as u32,
        vtf.height as u32,
    ))
}

pub fn vtf_texture_format_to_wgpu(fmt: VtfTextureFormat) -> Option<wgpu::TextureFormat> {
    Some(match fmt {
        VtfTextureFormat::None => return None,
        VtfTextureFormat::Rgba8888 => wgpu::TextureFormat::Rgba8UnormSrgb,
        VtfTextureFormat::Abgr8888 => return None,
        VtfTextureFormat::Rgb888 => return None,
        VtfTextureFormat::Bgr888 => return None,
        VtfTextureFormat::Rgb565 => return None,
        VtfTextureFormat::I8 => wgpu::TextureFormat::R8Unorm,
        VtfTextureFormat::Ia88 => wgpu::TextureFormat::Rg8Unorm,
        VtfTextureFormat::P8 => return None,
        VtfTextureFormat::A8 => wgpu::TextureFormat::R8Unorm,
        VtfTextureFormat::Rgb888Bluescreen => return None,
        VtfTextureFormat::Bgr888Bluescreen => return None,
        VtfTextureFormat::Argb8888 => return None,
        VtfTextureFormat::Bgra8888 => wgpu::TextureFormat::Bgra8UnormSrgb,
        VtfTextureFormat::Dxt1 => wgpu::TextureFormat::Bc1RgbaUnormSrgb,
        VtfTextureFormat::Dxt3 => wgpu::TextureFormat::Bc2RgbaUnormSrgb,
        VtfTextureFormat::Dxt5 => wgpu::TextureFormat::Bc3RgbaUnormSrgb,
        VtfTextureFormat::Bgrx8888 => wgpu::TextureFormat::Bgra8UnormSrgb,
        VtfTextureFormat::Bgr565 => return None,
        VtfTextureFormat::Bgrx5551 => return None,
        VtfTextureFormat::Bgra4444 => return None,
        VtfTextureFormat::Dxt1A => wgpu::TextureFormat::Bc1RgbaUnormSrgb,
        VtfTextureFormat::Bgra5551 => return None,
        VtfTextureFormat::Uv88 => return None,
        VtfTextureFormat::Uvwq8888 => return None,
        VtfTextureFormat::Rgba16161616F => wgpu::TextureFormat::Rgba16Float,
        VtfTextureFormat::Rgba16161616 => wgpu::TextureFormat::Rgba16Unorm,
        VtfTextureFormat::Uvlx8888 => return None,
    })
}

pub fn create_pink_checkerboard(width: u32, height: u32) -> Vec<u8> {
    let mut data = vec![0; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let i = (y * width + x) as usize;
            data[i * 4 + 0] = 255;
            data[i * 4 + 1] = 0;
            data[i * 4 + 2] = 255;
            data[i * 4 + 3] = 255;
        }
    }
    data
}
