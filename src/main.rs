use crate::app::App;
use binrw::BinReaderExt;
use winit::event_loop::EventLoop;

mod app;
mod iad;
mod input;
mod pipeline;
mod renderer;
mod state;

fn main() -> anyhow::Result<()> {
    env_logger::builder()
        .filter_level(log::LevelFilter::Info)
        .filter_module("wgpu_core", log::LevelFilter::Warn)
        .filter_module("wgpu_hal", log::LevelFilter::Off)
        .format_timestamp(None)
        .init();

    let event_loop = EventLoop::new()?;
    let mut app = App::new()?;
    event_loop.run_app(&mut app)?;
    Ok(())
}
