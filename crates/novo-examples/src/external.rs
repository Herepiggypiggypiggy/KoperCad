//! Examples that come from an add-on (add-on API 3, contribution kind `example`).
//!
//! An add-on lists `example.toml` of each example folder under `[[contribute]] kind = "example"`;
//! the other four files of the spec (`devices.toml`, `drawing.toml`, `wiring.toml`,
//! `cabinet.toml`) sit beside it in the package. This module turns those files into a [`Spec`]
//! the same way the program reads its own spec folders, so a kit example builds, gates and
//! verifies exactly like a shipped one. It knows nothing about add-on packages: the caller
//! passes a reader (the app passes `AddonSet::read_file`, which checks the hashes again).

use crate::spec::{Spec, SpecError, SpecSources};

/// One example of an add-on, parsed.
#[derive(Debug, Clone, PartialEq)]
pub struct ExternalExample {
    /// The add-on that carries it.
    pub addon: String,
    /// The example's own id (`example.toml` `id`).
    pub id: String,
    /// Project name, as shown in the lists.
    pub name: String,
    pub description: String,
    pub spec: Spec,
    /// The planted defects of its design review project, when the folder has a `defects.toml`.
    pub defects: Option<crate::defects::Defects>,
}

/// Why an add-on example could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalError {
    pub addon: String,
    pub path: String,
    pub message: String,
}

impl std::fmt::Display for ExternalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({}): {}", self.addon, self.path, self.message)
    }
}

impl std::error::Error for ExternalError {}

/// Why a package path cannot be an example path, or `None`. Checked here as well as by the
/// package reader, so this loader is safe with any reader (a folder in a test, a future cache):
/// no `..`, no absolute path, no drive letter, no backslash, no empty or `.` segment, no control
/// characters.
fn unsafe_path(path: &str) -> Option<&'static str> {
    if path.is_empty() {
        return Some("the example path is empty");
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return Some("the example path must not be absolute");
    }
    if path.contains('\\') || path.contains(':') {
        return Some("the example path must use / and no drive letter");
    }
    if path.chars().any(char::is_control) {
        return Some("the example path has a control character");
    }
    if path
        .split('/')
        .any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        return Some("the example path must not contain .., . or empty parts");
    }
    None
}

/// Reads one example. `read(addon, path)` returns the text of a file of the add-on's package.
pub fn load_one(
    addon: &str,
    example_toml: &str,
    read: &dyn Fn(&str, &str) -> Result<String, String>,
) -> Result<ExternalExample, ExternalError> {
    let err = |message: String| ExternalError {
        addon: addon.to_owned(),
        path: example_toml.to_owned(),
        message,
    };
    if let Some(why) = unsafe_path(example_toml) {
        return Err(err(why.into()));
    }
    let folder = match example_toml.rsplit_once('/') {
        Some((folder, "example.toml")) => format!("{folder}/"),
        None if example_toml == "example.toml" => String::new(),
        _ => return Err(err("an example file must be named example.toml".into())),
    };
    let get = |file: &str| read(addon, &format!("{folder}{file}")).map_err(err);
    let (example, devices, drawing, wiring, cabinet) = (
        get("example.toml")?,
        get("devices.toml")?,
        get("drawing.toml")?,
        get("wiring.toml")?,
        get("cabinet.toml")?,
    );
    let spec = Spec::parse(&SpecSources {
        example: &example,
        devices: &devices,
        drawing: &drawing,
        wiring: &wiring,
        cabinet: &cabinet,
    })
    .map_err(|e: SpecError| err(e.to_string()))?;
    // Optional: a folder without a defects.toml has no design review project.
    let defects = match read(addon, &format!("{folder}defects.toml")) {
        Ok(text) => Some(
            crate::defects::Defects::parse(&text).map_err(|e| err(format!("defects.toml: {e}")))?,
        ),
        Err(_) => None,
    };
    Ok(ExternalExample {
        addon: addon.to_owned(),
        id: spec.example.id.clone(),
        name: spec.example.name.clone(),
        description: spec.example.description.clone(),
        spec,
        defects,
    })
}

/// Reads every `(add-on id, example.toml path)` of `contributions` (what
/// `AddonSet::contributions("example")` returns). A broken one is returned as an error so the
/// manager can say why; the others are still usable. Examples are sorted by add-on and id.
pub fn load_all(
    contributions: &[(String, String)],
    read: &dyn Fn(&str, &str) -> Result<String, String>,
) -> (Vec<ExternalExample>, Vec<ExternalError>) {
    let mut ok = Vec::new();
    let mut bad = Vec::new();
    for (addon, path) in contributions {
        match load_one(addon, path, read) {
            Ok(e) => ok.push(e),
            Err(e) => bad.push(e),
        }
    }
    ok.sort_by(|a, b| (&a.addon, &a.id).cmp(&(&b.addon, &b.id)));
    (ok, bad)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::build_spec;
    use novo_core::Document;

    fn reader(folder: &'static str) -> impl Fn(&str, &str) -> Result<String, String> {
        move |addon, path| {
            assert_eq!(addon, "kit");
            let file = path
                .strip_prefix("data/examples/door/")
                .ok_or_else(|| format!("{path} is not in the package"))?;
            std::fs::read_to_string(std::path::Path::new(folder).join(file))
                .map_err(|e| format!("{path}: {e}"))
        }
    }

    const DOOR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/roller-door");

    #[test]
    fn an_add_on_example_builds_like_the_embedded_one() {
        let read = reader(DOOR);
        let one = load_one("kit", "data/examples/door/example.toml", &read).unwrap();
        assert_eq!(one.addon, "kit");
        assert_eq!(one.spec, crate::spec::embedded::roller_door());
        let mut a = Document::new(novo_core::Project::new(""));
        build_spec(&mut a, &one.spec).unwrap();
        let mut b = Document::new(novo_core::Project::new(""));
        build_spec(&mut b, &crate::spec::embedded::roller_door()).unwrap();
        assert_eq!(a.project().to_json(), b.project().to_json());
    }

    #[test]
    fn broken_ones_are_reported_and_the_rest_still_load() {
        let read = reader(DOOR);
        let list = vec![
            (
                "kit".to_owned(),
                "data/examples/door/example.toml".to_owned(),
            ),
            (
                "kit".to_owned(),
                "data/examples/missing/example.toml".to_owned(),
            ),
            ("kit".to_owned(), "data/examples/door/other.toml".to_owned()),
        ];
        let (ok, bad) = load_all(&list, &read);
        assert_eq!(ok.len(), 1);
        assert_eq!(bad.len(), 2);
        assert!(bad.iter().any(|e| e.message.contains("must be named")));
        assert!(bad.iter().any(|e| e.path.contains("missing")));
    }

    #[test]
    fn hostile_paths_never_reach_the_reader() {
        let read = |_: &str, path: &str| -> Result<String, String> {
            panic!("the reader was asked for {path:?}")
        };
        for bad in [
            "../example.toml",
            "data/../../example.toml",
            "data/examples/../../../etc/example.toml",
            "/etc/example.toml",
            "\\evil\\share\\example.toml",
            "C:/x/example.toml",
            "data\\examples\\example.toml",
            "data//example.toml",
            "./example.toml",
            "data/./example.toml",
            "data/x\u{0}/example.toml",
            "",
        ] {
            let e = load_one("kit", bad, &read).unwrap_err();
            assert!(e.message.contains("example path"), "{bad:?}: {e}");
        }
    }

    #[test]
    fn a_spec_this_build_cannot_read_is_named() {
        let read = |_: &str, path: &str| -> Result<String, String> {
            if path.ends_with("example.toml") {
                Ok("schema = 99\n".to_owned())
            } else {
                Ok(String::new())
            }
        };
        let e = load_one("kit", "x/example.toml", &read).unwrap_err();
        assert!(e.message.contains("example.toml"), "{e}");
    }
}
