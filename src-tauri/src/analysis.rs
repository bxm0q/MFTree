use crate::{
    Result,
    scanner::{Index, Node},
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, PartialEq, Clone, Default)]
#[serde(default)]
pub struct Query {
    pub parent: u32,
    pub text: String,
    pub large: bool,
    pub min: u64,
    pub ext: String,
    pub category: String,
    pub sort: String,
    pub asc: bool,
}
pub struct Cache {
    query: Query,
    ids: Vec<u32>,
}
#[derive(Serialize)]
pub struct Row {
    pub id: u32,
    pub parent: u32,
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub size: String,
    pub modified: Option<u64>,
    pub files: u32,
    pub ext: String,
    pub category: &'static str,
}
#[derive(Serialize)]
pub struct MapPage {
    pub rows: Vec<Row>,
    pub total: usize,
    pub offset: usize,
}
#[derive(Serialize)]
pub struct Page {
    total: usize,
    pub rows: Vec<Row>,
    crumbs: Vec<(u32, String)>,
    size: String,
    offset: usize,
}
fn category(n: &Node) -> &'static str {
    if n.dir() {
        return "Папки";
    }
    match n.extension().as_str() {
        "mp4" | "mov" | "avi" | "mkv" | "wmv" | "webm" | "m4v" | "flv" => "Відео",
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "tif" | "tiff" | "svg" | "heic"
        | "raw" => "Зображення",
        "zip" | "7z" | "tar" | "gz" | "rar" | "xz" | "bz2" | "iso" => "Архіви",
        "pdf" | "doc" | "docx" | "txt" | "xls" | "xlsx" | "csv" | "ppt" | "pptx" | "md" | "rtf"
        | "odt" => "Документи",
        "exe" | "dll" | "msi" | "sys" | "msix" | "com" => "Програми",
        _ => "Інші",
    }
}
pub fn modified(t: u64) -> Option<u64> {
    t.checked_sub(116444736000000000).map(|v| v / 10000)
}
impl Index {
    pub fn row(&self, id: u32) -> Row {
        let n = &self.nodes[id as usize];
        Row {
            id,
            parent: n.parent,
            name: n.name.to_string_lossy().into_owned(),
            path: self.path(id).to_string_lossy().into_owned(),
            dir: n.dir(),
            size: n.size.to_string(),
            modified: modified(n.modified),
            files: n.files,
            ext: n.extension(),
            category: category(n),
        }
    }
    fn select(&self, q: &Query) -> Result<Vec<u32>> {
        let mut stack = vec![q.parent];
        let mut ids = Vec::new();
        let text = q.text.trim().to_lowercase();
        let ext: Vec<_> = q
            .ext
            .split([',', ' ', ';'])
            .map(|s| s.trim_start_matches('.').to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        while let Some(dir) = stack.pop() {
            let folder = self.node(dir)?;
            for id in folder.first..folder.end {
                let n = &self.nodes[id as usize];
                if n.dir() && (q.large || !text.is_empty()) {
                    stack.push(id)
                }
                if q.large
                    && (n.dir()
                        || n.size < q.min
                        || (!ext.is_empty() && !ext.contains(&n.extension()))
                        || (!q.category.is_empty() && category(n) != q.category))
                {
                    continue;
                }
                if !text.is_empty() && !n.name.to_string_lossy().to_lowercase().contains(&text) {
                    continue;
                }
                ids.try_reserve(1)
                    .map_err(|_| "Недостатньо пам’яті для запиту")?;
                ids.push(id);
            }
        }
        ids.sort_unstable_by(|&a, &b| {
            let (x, y) = (&self.nodes[a as usize], &self.nodes[b as usize]);
            let ord = match q.sort.as_str() {
                "name" => x.name.cmp(&y.name),
                "modified" => x.modified.cmp(&y.modified),
                "ext" => x.extension().cmp(&y.extension()),
                "files" => x.files.cmp(&y.files),
                _ => x.size.cmp(&y.size),
            };
            (if q.asc { ord } else { ord.reverse() })
                .then_with(|| x.name.cmp(&y.name))
                .then(a.cmp(&b))
        });
        Ok(ids)
    }
    pub fn file_tiles(
        &self,
        parent: u32,
        offset: usize,
        limit: usize,
        focus: Option<u32>,
    ) -> Result<MapPage> {
        let q = Query {
            parent,
            large: true,
            ..Default::default()
        };
        let mut cache = self.map_cache.lock().unwrap();
        if cache.as_ref().is_none_or(|c| c.query != q) {
            *cache = None;
            let ids = self.select(&q)?;
            *cache = Some(Cache { query: q, ids });
        }
        let ids = &cache.as_ref().unwrap().ids;
        let total = ids.len();
        let limit = limit.clamp(1, 500);
        let start = focus
            .and_then(|id| ids.iter().position(|&i| i == id))
            .unwrap_or(offset)
            .min(total.saturating_sub(1))
            / limit
            * limit;
        let page = &ids[start..total.min(start + limit)];
        Ok(MapPage {
            rows: page.iter().map(|&i| self.row(i)).collect(),
            total,
            offset: start,
        })
    }
    pub fn page(&self, q: Query, offset: usize, focus: Option<u32>) -> Result<Page> {
        let mut cache = self.cache.lock().unwrap();
        if cache.as_ref().is_none_or(|c| c.query != q) {
            *cache = None;
            *cache = Some(Cache {
                ids: self.select(&q)?,
                query: q.clone(),
            });
        }
        let ids = &cache.as_ref().unwrap().ids;
        let offset = focus
            .and_then(|id| ids.iter().position(|&i| i == id))
            .unwrap_or(offset)
            .min(ids.len());
        let rows = ids
            .iter()
            .skip(offset)
            .take(250)
            .map(|&i| self.row(i))
            .collect();
        let mut crumbs = Vec::new();
        let mut id = q.parent;
        loop {
            let n = self.node(id)?;
            crumbs.push((id, n.name.to_string_lossy().into_owned()));
            if id == 0 {
                break;
            }
            id = n.parent;
        }
        crumbs.reverse();
        Ok(Page {
            offset,
            total: ids.len(),
            size: self.node(q.parent)?.size.to_string(),
            rows,
            crumbs,
        })
    }
}
