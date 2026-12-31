//! W3-I18: High-level interning facade combining `AppendVec<Vec<u8>>` + `AtomicIndex`.
use crate::w3_i01::{AppendVec, Reader, Writer};
use crate::w3_i02::{hash_bytes_u64, AtomicIndex};
use crate::w3_i15::StorageError;

#[derive(Debug)]
pub struct ByteInterner {
    writer: Writer<Vec<u8>>,
    reader: Reader<Vec<u8>>,
    index: AtomicIndex,
}

impl ByteInterner {
    pub fn new(chunk_len: usize, max_chunks: usize, index_slots: usize) -> Result<Self, StorageError> {
        let av = AppendVec::new(chunk_len, max_chunks)?;
        let (writer, reader) = av.split();
        let index = AtomicIndex::with_capacity(index_slots)?;
        Ok(Self {
            writer,
            reader,
            index,
        })
    }

    pub fn intern(&mut self, bytes: &[u8]) -> Result<u32, StorageError> {
        let h = hash_bytes_u64(bytes);
        if let Some(existing) = self.index.lookup_with(h, |id| {
            self.reader
                .try_get(id as usize)
                .map(|v| v.as_slice() == bytes)
                .unwrap_or(false)
        }) {
            return Ok(existing);
        }
        let next_id = self.writer.push(bytes.to_vec())?;
        let resolved = self.index.get_or_insert_with(h, next_id, |id| {
            self.reader
                .try_get(id as usize)
                .map(|v| v.as_slice() == bytes)
                .unwrap_or(false)
        })?;
        Ok(resolved)
    }

    pub fn get(&self, id: u32) -> Option<Vec<u8>> {
        self.reader.try_get(id as usize)
    }

    pub fn len(&self) -> usize {
        self.writer.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
