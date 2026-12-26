use super::AudioSource;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// A plain on-disk file source.
pub struct FileSource {
    file: File,
    len: Option<u64>,
}

impl FileSource {
    pub fn open(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let file = File::open(path)?;
        let len = file.metadata().ok().map(|m| m.len());
        Ok(Self { file, len })
    }
}

impl Read for FileSource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.file.read(buf)
    }
}

impl Seek for FileSource {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.file.seek(pos)
    }
}

impl AudioSource for FileSource {
    fn byte_len(&self) -> Option<u64> {
        self.len
    }

    fn is_seekable(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn reads_and_reports_len() {
        let dir = std::env::temp_dir().join(format!(
            "audio-engine-file-source-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tiny.bin");
        std::fs::File::create(&path)
            .unwrap()
            .write_all(b"abcdef")
            .unwrap();

        let mut source = FileSource::open(&path).unwrap();
        assert_eq!(source.byte_len(), Some(6));
        assert!(source.is_seekable());

        let mut buf = [0u8; 3];
        source.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"abc");
        source.seek(SeekFrom::Start(0)).unwrap();
        source.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"abc");

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
