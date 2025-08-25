use crate::filesystem;
use crate::iad::Iad;
use crate::input::KeyboardState;
use crate::renderer::cam::Camera;
use crate::renderer::map_static::StaticMapGeometry;
use crate::renderer::vtf::{create_pink_checkerboard, load_vtf_data};
use anyhow::Context;
use binrw::BinReaderExt;
use clap::Parser;
use futures::executor::block_on;
use glam::Mat4;
use rusty_source::bsp::{Bsp, BspFile};
use rusty_source::vpk::VpkFile;
use rusty_source::vtf::VtfHeader;
use std::borrow::Cow;
use std::fs::File;
use std::io::{BufReader, Cursor, Write};
use std::sync::Arc;
use std::time::Instant;
use wgpu::util::{DeviceExt, TextureDataOrder};
use wgpu::{BindGroupDescriptor, CompareFunction};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

pub struct App<'app> {
    pub window: Option<Arc<Window>>,
    pub iad: Iad<'app>,
    keyboard: KeyboardState,
    camera: Camera,
    last_frame: Instant,

    bsp: Bsp,
    map_geometry: StaticMapGeometry<'app>,
    map_geometry_pipeline: wgpu::RenderPipeline,
    texture_bindgroup: wgpu::BindGroup,

    depth_view: wgpu::TextureView,
    depth: wgpu::Texture,
}

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    #[arg(short, long)]
    mount: Vec<String>,

    bsp: String,
}

impl<'app> App<'app> {
    pub fn new() -> anyhow::Result<Self> {
        let iad = block_on(Iad::new()).context("Failed to create IAD")?;
        // dxc.compile(
        //     "
        //     #include \"shading/pbr.hlsl\"
        //     ",
        //     "test.hlsl",
        //     ShaderType::Pixel,
        // )?;

        let args = Args::parse();
        info!("Args: {args:?}");

        let mut mounts: Vec<Box<dyn filesystem::Mountable>> = vec![];
        for mount in &args.mount {
            let vpk = VpkFile::new(File::open(mount)?, Some(mount.clone()))?;
            mounts.push(Box::new(vpk));
        }

        let mut bspfile = BspFile::new(BufReader::new(File::open(args.bsp)?))?;
        let bsp = Bsp::parse(&mut bspfile)?;

        if let Ok(pakfile) = bspfile.read_lump_raw(40) {
            File::create("pak.zip")?.write_all(&pakfile)?;
            let cursor = Cursor::new(pakfile);
            let zip = zip::ZipArchive::new(cursor)?;
            mounts.push(Box::new(zip));
        }

        let shader = iad.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!(
                "../assets/shaders/simple.wgsl"
            ))),
        });

        let lightmap_bindgroup_layout =
            iad.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: None,
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let texture_bindgroup_layout =
            iad.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: None,
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let sampler = iad.create_sampler(&wgpu::SamplerDescriptor {
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let sampler_repeat = iad.create_sampler(&wgpu::SamplerDescriptor {
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            ..Default::default()
        });

        let mut map_geometry = StaticMapGeometry::new(&iad, &bsp)?;

        map_geometry.texture_bindgroups.clear();
        for td in &bsp.tex_data {
            let filename = &bsp.texdata_string_table[td.name_index as usize];
            let path = format!("materials/{filename}.vtf");
            let mut vtf_data: Option<Vec<u8>> = None;

            for vpk in &mut mounts {
                match vpk.read_path(&path) {
                    Ok(o) => {
                        if let Some(data) = o {
                            vtf_data = Some(data);
                            break;
                        }
                    }
                    Err(e) => {
                        error!("File lookup failed for file '{path}' in mount '?': {e}");
                        continue;
                    }
                }
            }

            let (texture_data, texture_format, width, height) = if let Some(vtf_data) = vtf_data {
                let mut c = Cursor::new(vtf_data);
                match load_vtf_data(&mut c) {
                    Ok(o) => o,
                    Err(e) => {
                        error!("Failed to load texture {filename}: {e}");
                        (
                            create_pink_checkerboard(td.width as _, td.height as _),
                            wgpu::TextureFormat::Rgba8UnormSrgb,
                            td.width as u32,
                            td.height as u32,
                        )
                    }
                }
            } else {
                (
                    create_pink_checkerboard(td.width as _, td.height as _),
                    wgpu::TextureFormat::Rgba8UnormSrgb,
                    td.width as u32,
                    td.height as u32,
                )
            };

            let texture = iad.create_texture_with_data(
                &iad.queue,
                &wgpu::TextureDescriptor {
                    label: Some(filename.as_str()),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: texture_format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                TextureDataOrder::LayerMajor,
                &texture_data,
            );

            let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());

            map_geometry
                .texture_bindgroups
                .push(iad.create_bind_group(&BindGroupDescriptor {
                    layout: &texture_bindgroup_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&texture_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&sampler_repeat),
                        },
                    ],
                    label: Some(&format!("Bindgroup layout for texture {filename}")),
                }))
        }

        let lightmap_bindgroup = iad.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &lightmap_bindgroup_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&map_geometry.lightmap_texture.1),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        let pipeline_layout = iad.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&lightmap_bindgroup_layout, &texture_bindgroup_layout],
            push_constant_ranges: &[wgpu::PushConstantRange {
                range: 0..64,
                stages: wgpu::ShaderStages::VERTEX,
            }],
        });

        let map_geometry_pipeline = iad.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                compilation_options: Default::default(),
                buffers: std::slice::from_ref(&map_geometry.layout),
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Bgra8UnormSrgb,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });

        let depth = iad.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: 1920,
                height: 1080,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });

        let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());

        Ok(Self {
            window: None,
            map_geometry,
            camera: Camera::default(),
            keyboard: Default::default(),
            last_frame: Instant::now(),
            iad,
            map_geometry_pipeline,
            texture_bindgroup: lightmap_bindgroup,
            bsp,

            depth_view,
            depth,
        })
    }

    pub fn render(&mut self) {
        let Some(surface) = self.iad.surface.as_ref() else {
            return;
        };

        let delta_time = self.last_frame.elapsed().as_secs_f32();
        self.camera.update(&self.keyboard, delta_time);
        self.last_frame = Instant::now();

        let surface_texture = surface
            .get_current_texture()
            .expect("Failed to get current texture");

        let surface_view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // Render code here
        let mut encoder = self
            .iad
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &surface_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.02,
                            g: 0.02,
                            b: 0.02,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            let resolution = self
                .window
                .as_ref()
                .map(|m| (m.inner_size().width, m.inner_size().height))
                .unwrap_or((1280, 720));

            pass.set_pipeline(&self.map_geometry_pipeline);
            pass.set_push_constants(
                wgpu::ShaderStages::VERTEX,
                0,
                bytemuck::cast_slice(&[Mat4::perspective_rh(
                    90f32.to_radians(),
                    resolution.0 as f32 / resolution.1 as f32,
                    0.1,
                    25000.0,
                ) * self.camera.view_matrix()]),
            );
            pass.set_bind_group(0, &self.texture_bindgroup, &[]);
            self.map_geometry.draw(&mut pass, &self.bsp);
        }

        self.iad.queue.submit(std::iter::once(encoder.finish()));
        surface_texture.present();
    }
}

impl<'app> ApplicationHandler for App<'app> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.window = Some(Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_inner_size(winit::dpi::LogicalSize::new(1920, 1080))
                        .with_title("TF2 Demo Viewer"),
                )
                .unwrap(),
        ));

        let window = self.window.as_ref().unwrap();
        self.iad
            .create_swapchain(window.clone())
            .expect("Failed to (re)create swapchain");
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                if event.physical_key == PhysicalKey::Code(KeyCode::Escape) {
                    event_loop.exit();
                }

                self.keyboard.process_keyevent(event);
            }
            // WindowEvent::Resized(_) => {
            //     let window = self.window.as_ref().unwrap();
            //     self.iad
            //         .create_swapchain(window.clone())
            //         .expect("Failed to recreate swapchain");
            // }
            WindowEvent::RedrawRequested => {
                self.render();
                if let Some(w) = self.window.as_ref() {
                    w.request_redraw()
                }
            }
            WindowEvent::CloseRequested => event_loop.exit(),
            _ => {}
        }
    }
}
