use crate::iad::Iad;
use anyhow::anyhow;
use rusty_source::bsp::lumps::BspColorRgbExp;
use rusty_source::bsp::Bsp;
use stb_rect_pack::Rect;
use std::iter::zip;
use wgpu::util::{DeviceExt, TextureDataOrder};
use wgpu::Extent3d;

pub struct LightmapPacker {
    pixels: Vec<u8>,
    /// Width/height of the lightmap
    size: usize,
}

impl LightmapPacker {
    // Must be divisible by 2
    const PADDING: usize = 2;
    const PADDING_HALF: usize = Self::PADDING / 2;

    pub fn new(size: usize) -> Self {
        Self {
            size,
            pixels: vec![0u8; size * size * 4],
        }
    }

    pub fn create_texture(&self, iad: &Iad) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = iad.create_texture_with_data(
            &iad.queue,
            &wgpu::TextureDescriptor {
                label: Some("Lightmap texture"),
                size: Extent3d {
                    height: self.size as _,
                    width: self.size as _,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[wgpu::TextureFormat::Rgba8UnormSrgb],
            },
            TextureDataOrder::LayerMajor,
            &self.pixels,
        );

        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(wgpu::TextureFormat::Rgba8UnormSrgb),
            dimension: Some(wgpu::TextureViewDimension::D2),
            ..Default::default()
        });

        (texture, view)
    }

    pub fn build_lightmap(&mut self, bsp: &Bsp) -> anyhow::Result<Vec<Rect>> {
        let mut lightmap_uvs = Vec::with_capacity(bsp.faces.len());
        for f in &bsp.faces {
            lightmap_uvs.push(Rect::new(
                f.lightmap_size[0] + 1 + Self::PADDING as i32,
                f.lightmap_size[1] + 1 + Self::PADDING as i32,
            ));
        }

        stb_rect_pack::pack(&mut lightmap_uvs, self.size as i32, self.size as i32)
            .map_err(|_| anyhow!("Failed to pack lightmap rectangles"))?;

        // TODO: Rects should be padded by an extension of the pixel data (a la clip texture wrapping)
        for (f, rect) in zip(&bsp.faces, &mut lightmap_uvs) {
            // Adjust rects to remove padding
            rect.width -= Self::PADDING as i32;
            rect.height -= Self::PADDING as i32;
            rect.packed_top_left_x += Self::PADDING_HALF as i32;
            rect.packed_top_left_y += Self::PADDING_HALF as i32;

            if f.lightmap_data_offset >= 0 {
                self.set_rect_pixels(
                    rect,
                    &bsp.lightmap_data[(f.lightmap_data_offset as usize / 4)..],
                );
            }
        }

        Ok(lightmap_uvs)
    }

    fn set_rect_pixels(&mut self, r: &Rect, data: &[BspColorRgbExp]) {
        let start_y = r.packed_top_left_y as usize;
        let start_x = r.packed_top_left_x as usize;
        let width = r.width as usize;
        let height = r.height as usize;

        // Lightmap data
        for y in 0..height + Self::PADDING {
            let y_in_lightmap = start_y.saturating_sub(Self::PADDING_HALF) + y;
            let real_y = y.saturating_sub(Self::PADDING_HALF).clamp(0, height - 1);

            for x in 0..width + Self::PADDING {
                let x_in_lightmap = start_x.saturating_sub(Self::PADDING_HALF) + x;
                let real_x = x.saturating_sub(Self::PADDING_HALF).clamp(0, width - 1);

                let offset = real_y * width + real_x;
                let c = data[offset];
                self.set_pixel(x_in_lightmap, y_in_lightmap, c.to_srgb());
            }
        }
    }

    /// Silently fails if either coordinate is out of bounds
    #[inline(always)]
    fn set_pixel(&mut self, x: usize, y: usize, pixel: [u8; 3]) {
        if x > self.size || y > self.size {
            return;
        }

        let start = (y * self.size + x) * 4;
        self.pixels[start..start + 4].copy_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
    }

    pub fn size(&self) -> usize {
        self.size
    }
}
