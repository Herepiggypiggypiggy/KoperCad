//! The raw text files of the content kinds of add-on API 3 (`manifest::CONTENT_KINDS`) of the
//! running add-ons (`AddonSet::content`), for the kinds a reader outside this crate parses: the files of a `lesson-pack` folder, the one file of a `safety-function-set`. The
//! program asks for a kind; this module hands back the text, every file checked against the
//! hash in the manifest again. It does not understand what the files mean: the crate that reads
//! that kind does (`novo-learn` for lesson packs, `novo-checks` for safety function sets).
//!
//! A disabled, failed or removed add-on gives nothing, so a kit that is switched off leaves no
//! lessons and no function sets behind.

use crate::manifest::CONTENT_KINDS;
use crate::store::AddonSet;

/// Largest text file read from a package folder (a lesson's sample project is the big one).
pub const MAX_FILE_BYTES: usize = 2 * 1024 * 1024;
/// Most files read from one contribution.
pub const MAX_FILES: usize = 2000;

/// One text file of a contribution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentFile {
    /// Path inside the package.
    pub path: String,
    /// Path relative to the folder of the contributed file, `/` separated.
    pub rel: String,
    pub text: String,
}

/// One `[[contribute]]` of a content kind with the files that belong to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentItem {
    pub addon_id: String,
    pub addon_name: String,
    pub kind: String,
    /// The package path the manifest lists as the contribution (`.../lesson-pack.toml`).
    pub main: String,
    /// The listed file for a one-file kind, every `.toml` and `.json` file in its folder for a
    /// folder kind. Sorted by path.
    pub files: Vec<ContentFile>,
}

impl ContentItem {
    /// The text of the file at this relative path.
    pub fn file(&self, rel: &str) -> Option<&str> {
        self.files
            .iter()
            .find(|f| f.rel == rel)
            .map(|f| f.text.as_str())
    }
}

/// What reading found: the items and one sentence per file that was refused.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RawContent {
    pub items: Vec<ContentItem>,
    pub notes: Vec<String>,
}

/// Kinds whose contribution is the whole folder of the listed file.
pub fn is_folder_kind(kind: &str) -> bool {
    matches!(kind, "example" | "lesson-pack")
}

impl AddonSet {
    /// The contributions of `kind` from running add-ons, with their text files. `kind` must be
    /// one of `CONTENT_KINDS`; any other gives nothing.
    pub fn content(&self, kind: &str) -> RawContent {
        let mut out = RawContent::default();
        if !CONTENT_KINDS.iter().any(|(k, _)| *k == kind) {
            return out;
        }
        for entry in self.enabled() {
            let Some(manifest) = &entry.manifest else {
                continue;
            };
            for c in manifest.contributions.iter().filter(|c| c.kind == kind) {
                let folder = if is_folder_kind(kind) {
                    c.file.rsplit_once('/').map(|(f, _)| format!("{f}/"))
                } else {
                    None
                };
                let mut paths: Vec<&String> = manifest
                    .files
                    .keys()
                    .filter(|p| match &folder {
                        Some(f) => p.starts_with(f.as_str()),
                        None => **p == c.file,
                    })
                    .filter(|p| p.ends_with(".toml") || p.ends_with(".json"))
                    .collect();
                paths.sort();
                let mut item = ContentItem {
                    addon_id: entry.id.clone(),
                    addon_name: manifest.addon.name.clone(),
                    kind: kind.to_owned(),
                    main: c.file.clone(),
                    files: Vec::new(),
                };
                for path in paths {
                    if item.files.len() >= MAX_FILES {
                        out.notes.push(format!(
                            "{}: {path} skipped, more than {MAX_FILES} files",
                            entry.id
                        ));
                        break;
                    }
                    match self.read_file(&entry.id, path) {
                        Ok(bytes) if bytes.len() > MAX_FILE_BYTES => out.notes.push(format!(
                            "{}: {path} skipped, larger than {MAX_FILE_BYTES} bytes",
                            entry.id
                        )),
                        Ok(bytes) => match String::from_utf8(bytes) {
                            Ok(text) => item.files.push(ContentFile {
                                path: path.clone(),
                                rel: folder
                                    .as_deref()
                                    .map_or(path.as_str(), |f| &path[f.len()..])
                                    .to_owned(),
                                text,
                            }),
                            Err(_) => out
                                .notes
                                .push(format!("{}: {path} skipped, not UTF-8 text", entry.id)),
                        },
                        Err(e) => out.notes.push(format!("{}: {path} skipped, {e}", entry.id)),
                    }
                }
                if !item.files.iter().any(|f| f.path == item.main) {
                    out.notes.push(format!(
                        "{}: {} could not be read, the {kind} is left out",
                        entry.id, item.main
                    ));
                    continue;
                }
                out.items.push(item);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use crate::pack::pack_parts;
    use crate::store::{AppInfo, InstallOptions, Store};
    use crate::version::Version;

    fn store(dir: &std::path::Path) -> Store {
        Store::new(
            dir,
            AppInfo {
                version: Version::new(0, 1, 0),
                api_version: crate::API_VERSION,
            },
        )
    }

    fn manifest(contribs: &str) -> String {
        format!(
            "[addon]\nid = \"kit\"\nname = \"Kit\"\nversion = \"1.0.0\"\npublisher = \"Tester\"\napi_version = 3\n\n{contribs}"
        )
    }

    fn install(store: &Store, contribs: &str, data: &[(&str, &str)]) {
        let data: Vec<(String, Vec<u8>)> = data
            .iter()
            .map(|(p, t)| ((*p).to_owned(), t.as_bytes().to_vec()))
            .collect();
        let bytes = pack_parts(manifest(contribs).as_bytes(), &data, None).expect("packs");
        store
            .install_bytes(
                &bytes,
                InstallOptions {
                    accept_unsigned: true,
                    enable: true,
                },
            )
            .expect("installs");
    }

    #[test]
    fn a_folder_kind_gives_its_folder_and_a_file_kind_only_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path());
        install(
            &store,
            "[[contribute]]\nkind = \"lesson-pack\"\nfile = \"data/lessons/lesson-pack.toml\"\n\n[[contribute]]\nkind = \"safety-function-set\"\nfile = \"data/a.safety-set.toml\"\n",
            &[
                ("data/lessons/lesson-pack.toml", "x = 1"),
                ("data/lessons/hoist/lesson.toml", "y = 2"),
                ("data/lessons/hoist/project.json", "{}"),
                ("data/lessons/note.txt", "ignored"),
                ("data/a.safety-set.toml", "z = 3"),
                ("data/b.safety-set.toml", "not listed"),
            ],
        );
        let set = store.scan();
        let packs = set.content("lesson-pack");
        assert_eq!(packs.notes, Vec::<String>::new());
        assert_eq!(packs.items.len(), 1);
        let rels: Vec<&str> = packs.items[0]
            .files
            .iter()
            .map(|f| f.rel.as_str())
            .collect();
        assert_eq!(
            rels,
            [
                "hoist/lesson.toml",
                "hoist/project.json",
                "lesson-pack.toml"
            ]
        );
        assert_eq!(packs.items[0].file("hoist/lesson.toml"), Some("y = 2"));
        let sets = set.content("safety-function-set");
        assert_eq!(sets.items.len(), 1);
        assert_eq!(sets.items[0].files.len(), 1);
        assert_eq!(sets.items[0].files[0].rel, "data/a.safety-set.toml");
        assert!(set.content("not-a-kind").items.is_empty());
    }

    #[test]
    fn a_switched_off_add_on_gives_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path());
        install(
            &store,
            "[[contribute]]\nkind = \"safety-function-set\"\nfile = \"data/a.safety-set.toml\"\n",
            &[("data/a.safety-set.toml", "z = 3")],
        );
        assert_eq!(store.scan().content("safety-function-set").items.len(), 1);
        store.set_enabled("kit", false).unwrap();
        assert!(store.scan().content("safety-function-set").items.is_empty());
    }

    #[test]
    fn a_changed_file_is_left_out_and_said() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path());
        install(
            &store,
            "[[contribute]]\nkind = \"safety-function-set\"\nfile = \"data/a.safety-set.toml\"\n",
            &[("data/a.safety-set.toml", "z = 3")],
        );
        let set = store.scan();
        let entry = set.get("kit").unwrap();
        std::fs::write(entry.dir.join("data/a.safety-set.toml"), "z = 4").unwrap();
        let content = set.content("safety-function-set");
        assert!(content.items.is_empty());
        assert!(
            content.notes.iter().any(|n| n.contains("changed")),
            "{:?}",
            content.notes
        );
    }
}
