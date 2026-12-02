//! Part of the former single-file `cadmatch.rs`; no behaviour change.

use super::*;

/// Which parts a download set (document id) was matched to. Kept in the
/// library folder beside the records, so the 2D drawing that comes next
/// finds the same parts without naming them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CadLinks {
    pub(super) sets: BTreeMap<String, Vec<PartKey>>,
    /// File names (upper case) the maker's catalog lists for a part
    /// (BMEcat `MIME_SOURCE`); not something you matched yourself.
    pub(super) listed: BTreeMap<String, Vec<PartKey>>,
    /// The download sets of those file names, when they have one.
    pub(super) listed_sets: BTreeMap<String, Vec<PartKey>>,
}

#[derive(Serialize, Deserialize, Default)]
pub(super) struct LinksFile {
    pub(super) format: u32,
    #[serde(default)]
    pub(super) links: Vec<LinkRow>,
    /// Older files have none.
    #[serde(default)]
    pub(super) listed: Vec<ListedRow>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct ListedRow {
    pub(super) file_name: String,
    pub(super) manufacturer: String,
    pub(super) order_number: String,
}

#[derive(Serialize, Deserialize)]
pub(super) struct LinkRow {
    pub(super) doc_id: String,
    pub(super) manufacturer: String,
    pub(super) order_number: String,
}

pub(super) const LINKS_FILE: &str = "cad-links.json";

impl CadLinks {
    pub fn path_in(library_root: &Path) -> PathBuf {
        library_root.join(LINKS_FILE)
    }

    /// Reads the links of a library; a missing or unreadable file is no links.
    pub fn load(library_root: &Path) -> Self {
        let Ok(text) = fs::read_to_string(Self::path_in(library_root)) else {
            return CadLinks::default();
        };
        let Ok(file) = serde_json::from_str::<LinksFile>(&text) else {
            return CadLinks::default();
        };
        let mut links = CadLinks::default();
        for r in file.links {
            // A row that names no download set or no part links nothing.
            if [&r.doc_id, &r.manufacturer, &r.order_number]
                .iter()
                .any(|f| f.trim().is_empty())
            {
                continue;
            }
            links.add(&r.doc_id, &PartKey::new(&r.manufacturer, &r.order_number));
        }
        for r in file.listed {
            if [&r.file_name, &r.manufacturer, &r.order_number]
                .iter()
                .any(|f| f.trim().is_empty())
            {
                continue;
            }
            links.add_listed(
                &r.file_name,
                &PartKey::new(&r.manufacturer, &r.order_number),
            );
        }
        links
    }

    /// The parts the maker's catalog lists this file name for.
    pub fn listed_file(&self, file_name: &str) -> &[PartKey] {
        self.listed
            .get(&file_name.to_ascii_uppercase())
            .map_or(&[], Vec::as_slice)
    }

    /// The parts the maker's catalog lists files of this download set for.
    pub fn listed_set(&self, doc_id: &str) -> &[PartKey] {
        self.listed_sets
            .get(&doc_id.to_ascii_uppercase())
            .map_or(&[], Vec::as_slice)
    }

    /// Notes that the maker's catalog lists `file_name` for the part. When
    /// the name starts with a download set id, files of that set are tied to
    /// the part too (with less weight).
    pub fn add_listed(&mut self, file_name: &str, key: &PartKey) {
        let name = file_name.trim().to_ascii_uppercase();
        if name.is_empty() {
            return;
        }
        let keys = self.listed.entry(name).or_default();
        if !keys.contains(key) {
            keys.push(key.clone());
        }
        if let Some(doc) = doc_id_of(file_name) {
            let keys = self.listed_sets.entry(doc).or_default();
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        }
    }

    /// Adds the CAD files a BMEcat catalog lists to the links file of the
    /// library at `library_root`, keeping what is there. Returns how many
    /// file names the library now knows from catalogs.
    pub fn remember_listed(
        library_root: &Path,
        files: &[crate::bmecat::ListedCadFile],
    ) -> io::Result<usize> {
        let mut links = CadLinks::load(library_root);
        for f in files {
            links.add_listed(&f.file_name, &f.key);
        }
        links.save(library_root)?;
        Ok(links.listed_len())
    }

    /// How many file names the maker's catalogs listed.
    pub fn listed_len(&self) -> usize {
        self.listed.values().map(Vec::len).sum()
    }

    pub fn keys_for(&self, doc_id: &str) -> &[PartKey] {
        self.sets
            .get(&doc_id.to_ascii_uppercase())
            .map_or(&[], Vec::as_slice)
    }

    pub fn add(&mut self, doc_id: &str, key: &PartKey) {
        let keys = self.sets.entry(doc_id.to_ascii_uppercase()).or_default();
        if !keys.contains(key) {
            keys.push(key.clone());
        }
    }

    pub fn is_empty(&self) -> bool {
        self.sets.is_empty() && self.listed.is_empty()
    }

    /// Writes beside the library records (temp file and rename).
    pub fn save(&self, library_root: &Path) -> io::Result<()> {
        let file = LinksFile {
            format: 1,
            links: self
                .sets
                .iter()
                .flat_map(|(doc, keys)| {
                    keys.iter().map(|k| LinkRow {
                        doc_id: doc.clone(),
                        manufacturer: k.manufacturer().to_owned(),
                        order_number: k.order_number().to_owned(),
                    })
                })
                .collect(),
            listed: self
                .listed
                .iter()
                .flat_map(|(name, keys)| {
                    keys.iter().map(|k| ListedRow {
                        file_name: name.clone(),
                        manufacturer: k.manufacturer().to_owned(),
                        order_number: k.order_number().to_owned(),
                    })
                })
                .collect(),
        };
        fs::create_dir_all(library_root)?;
        let path = Self::path_in(library_root);
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(&file)?)?;
        fs::rename(&tmp, &path)
    }
}
