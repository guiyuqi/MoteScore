//! Reuse successful, immutable bakes across builds, verification and publication
//! in one open project. Never read executable function bodies from a cache on disk.
use crate::pack::Artifact;
use anyhow::Result;
use flate2::{Compression, read::DeflateDecoder, write::DeflateEncoder};
use std::{
    collections::{BTreeMap, VecDeque},
    io::Read,
    sync::{Arc, Mutex},
};

type Cached = (Artifact, BTreeMap<String, String>);
const LIMIT: usize = 96 * 1024 * 1024;
#[derive(Debug, Default)]
struct State {
    rows: VecDeque<(String, Arc<Vec<u8>>)>,
    size: usize,
    hits: usize,
    misses: usize,
}
#[derive(Clone, Debug, Default)]
pub(super) struct Cache(Arc<Mutex<State>>);

impl Cache {
    pub fn stats(&self) -> (usize, usize, usize) {
        let state = self.0.lock().unwrap();
        (state.hits, state.misses, state.size)
    }
    pub fn bake(&self, key: String, build: impl FnOnce() -> Result<Cached>) -> Result<Cached> {
        let hit = {
            let mut state = self.0.lock().unwrap();
            let index = state.rows.iter().position(|(k, _)| *k == key);
            index.map(|i| {
                let row = state.rows.remove(i).unwrap();
                let data = row.1.clone();
                state.rows.push_front(row);
                state.hits += 1;
                data
            })
        };
        if let Some(bytes) = hit {
            let mut json = vec![];
            DeflateDecoder::new(&bytes[..]).read_to_end(&mut json)?;
            return Ok(serde_json::from_slice(&json)?);
        }
        let value = build()?;
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::fast());
        serde_json::to_writer(&mut encoder, &value)?;
        let buf = encoder.finish()?;
        let mut state = self.0.lock().unwrap();
        state.misses += 1;
        if buf.len() <= LIMIT && !state.rows.iter().any(|(k, _)| *k == key) {
            while state.size + buf.len() > LIMIT || state.rows.len() >= 192 {
                state.size -= state.rows.pop_back().unwrap().1.len();
            }
            state.size += buf.len();
            state.rows.push_front((key, Arc::new(buf)));
        }
        Ok(value)
    }
}
