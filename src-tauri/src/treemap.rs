use crate::{Result, scanner::Index};
use serde::Serialize;
use std::collections::{BinaryHeap, HashMap};

const MAX_TILES: usize = 24000;
#[derive(Serialize)]
pub struct Tile {
    pub id: Option<u32>,
    pub parent: u32,
    pub name: String,
    pub size: String,
    pub ext: Option<String>,
}
#[derive(Serialize)]
pub struct Extension {
    pub ext: String,
    pub size: String,
    pub count: u32,
}
#[derive(Serialize)]
pub struct Tree {
    pub tiles: Vec<Tile>,
    pub extensions: Vec<Extension>,
    pub root: u32,
    pub path: String,
    pub size: String,
}
impl Index {
    pub fn treemap(&self, root: u32) -> Result<Tree> {
        let base = self.node(root)?;
        if !base.dir() {
            return Err("Не вдалося прочитати папку".into());
        }
        let mut stats = HashMap::<String, (u64, u32)>::new();
        let mut dirs = vec![root];
        while let Some(parent) = dirs.pop() {
            let dir = self.node(parent)?;
            for id in dir.first..dir.end {
                let n = &self.nodes[id as usize];
                if n.dir() {
                    dirs.push(id);
                    continue;
                }
                let entry = stats.entry(n.extension()).or_default();
                entry.0 += n.size;
                entry.1 += 1;
            }
        }
        let mut stats: Vec<_> = stats.into_iter().collect();
        stats.sort_unstable_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(&b.0)));
        let extensions = stats
            .into_iter()
            .take(512)
            .map(|(ext, (bytes, count))| Extension {
                ext,
                size: bytes.to_string(),
                count,
            })
            .collect();
        let mut tiles = Vec::new();
        let mut queue = BinaryHeap::from([(base.size, root)]);
        while let Some((bytes, parent)) = queue.pop() {
            let available = MAX_TILES - tiles.len();
            if available < 2 || bytes == 0 {
                break;
            }
            let dir = self.node(parent)?;
            let mut ids: Vec<u32> = (dir.first..dir.end)
                .filter(|&id| self.nodes[id as usize].size > 0)
                .collect();
            let weight = |&id: &u32| std::cmp::Reverse(self.nodes[id as usize].size);
            let budget = (((bytes as f64 / base.size as f64) * 16000.0).ceil() as usize)
                .max(4)
                .min(available);
            if ids.len() > budget {
                ids.select_nth_unstable_by_key(budget - 1, weight);
                ids.truncate(budget - 1);
            }
            ids.sort_unstable_by_key(weight);
            let mut rest = bytes;
            for id in ids {
                let n = &self.nodes[id as usize];
                rest -= n.size;
                if n.dir() {
                    queue.push((n.size, id))
                }
                tiles.push(Tile {
                    id: Some(id),
                    parent,
                    name: n.name.to_string_lossy().into_owned(),
                    size: n.size.to_string(),
                    ext: (!n.dir()).then(|| n.extension()),
                });
            }
            if rest > 0 {
                tiles.push(Tile {
                    id: None,
                    parent,
                    name: String::new(),
                    size: rest.to_string(),
                    ext: None,
                });
            }
        }
        Ok(Tree {
            tiles,
            extensions,
            root,
            path: self.path(root).to_string_lossy().into_owned(),
            size: base.size.to_string(),
        })
    }
}
