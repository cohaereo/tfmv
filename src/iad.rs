use anyhow::Context;
use std::ops::Deref;
use std::sync::Arc;
use wgpu::{
    DeviceDescriptor, InstanceDescriptor, PowerPreference, RequestAdapterOptions,
    SurfaceConfiguration,
};
use winit::window::Window;

pub struct Iad<'a> {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,

    pub surface: Option<wgpu::Surface<'a>>,
}

impl Deref for Iad<'_> {
    type Target = wgpu::Device;

    fn deref(&self) -> &Self::Target {
        &self.device
    }
}

impl<'a> Iad<'a> {
    pub async fn new() -> anyhow::Result<Self> {
        let instance = wgpu::Instance::new(InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            // flags: wgpu::InstanceFlags::GPU_BASED_VALIDATION,
            ..Default::default()
        });

        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                force_fallback_adapter: false,
                compatible_surface: None,

                power_preference: PowerPreference::HighPerformance,
            })
            .await
            .context("Failed to request adapter")?;

        let (device, queue) = adapter
            .request_device(
                &DeviceDescriptor {
                    label: None,
                    required_features: wgpu::Features::default()
                        | wgpu::Features::PUSH_CONSTANTS
                        | wgpu::Features::TEXTURE_COMPRESSION_BC,
                    required_limits: wgpu::Limits {
                        max_push_constant_size: 64,
                        ..Default::default()
                    },
                    memory_hints: Default::default(),
                },
                None,
            )
            .await
            .context("Failed to request device")?;

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            surface: None,
        })
    }

    pub fn create_swapchain(&mut self, target: Arc<Window>) -> anyhow::Result<()> {
        let surface = self.instance.create_surface(target.clone())?;
        surface.configure(
            &self.device,
            &SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: wgpu::TextureFormat::Bgra8UnormSrgb,
                width: target.inner_size().width,
                height: target.inner_size().height,
                // present_mode: Default::default(),
                present_mode: wgpu::PresentMode::Immediate,
                desired_maximum_frame_latency: 0,
                alpha_mode: Default::default(),
                view_formats: Default::default(),
            },
        );

        self.surface = Some(surface);

        Ok(())
    }
}
