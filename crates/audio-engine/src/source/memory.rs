use super::AudioSource;
use std::io::{Cursor, Read, Seek, SeekFrom};

/// An in-memory byte source, for tests and fully-buffered fixtures.
#[derive(Clone)]
pub struct MemorySource {
    cursor: Cursor<Vec<u8>>,
}

impl MemorySource {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self {
            cursor: Cursor::new(bytes),
        }
    }
}

impl Read for MemorySource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.cursor.read(buf)
    }
}

impl Seek for MemorySource {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.cursor.seek(pos)
    }
}

impl AudioSource for MemorySource {
    fn byte_len(&self) -> Option<u64> {
        Some(self.cursor.get_ref().len() as u64)
    }

    fn is_seekable(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_seeks() {
        let mut source = MemorySource::new(b"0123456789".to_vec());
        assert_eq!(source.byte_len(), Some(10));
        let mut buf = [0u8; 4];
        source.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"0123");
        source.seek(SeekFrom::Start(8)).unwrap();
        let mut tail = [0u8; 2];
        source.read_exact(&mut tail).unwrap();
        assert_eq!(&tail, b"89");
    }
}
