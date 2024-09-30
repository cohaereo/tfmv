use crate::filesystem::Mountable;
use rusty_source::vpk::VpkFile;
use std::io::{Read, Seek};

impl<R: Read + Seek> Mountable for VpkFile<R> {
    fn read_path(&mut self, path: &str) -> anyhow::Result<Option<Vec<u8>>> {
        self.read_data_from_path(path)
    }
}
