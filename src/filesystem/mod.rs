pub trait Mountable {
    fn read_path(&mut self, path: &str) -> anyhow::Result<Option<Vec<u8>>>;

    // /// Get all available paths in the mount point. All paths are lowercase
    // fn get_all_paths(&self) -> Vec<PathBuf>;
}

pub mod vpk;
pub mod zip;
