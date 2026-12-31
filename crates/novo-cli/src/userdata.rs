//! `remove-user-data`: what the uninstaller's "also remove my data" runs.
//!
//! It deletes only what KoperCAD itself writes, file by file, by name. Project files, recovery
//! copies, unsaved projects, signing keys, everything the person made (parts, macros, custom
//! devices, report designs and so on), the parts library, the lists only the person writes (`trusted-keys.toml`, `suppliers.json`), and every
//! file it does not know stay where they are. A folder goes only when it is empty, and a link or
//! junction is never followed. The old name's local folder (`%LOCALAPPDATA%\NovoElectric`) is not
//! touched at all: unsaved projects and tools that are not ours to remove live there.

use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use novo_addons::manifest::Manifest;

#[derive(Debug, clap::Args)]
pub(crate) struct Options {
    /// The local data folder (`%LOCALAPPDATA%`). Default: this user's.
    #[arg(long)]
    local: Option<PathBuf>,
    /// The roaming data folder (`%APPDATA%`). Default: this user's.
    #[arg(long)]
    roaming: Option<PathBuf>,
    /// Only list what would be removed.
    #[arg(long)]
    dry_run: bool,
}

pub(crate) fn run(options: Options, out: &mut dyn Write) -> Result<i32, crate::Failure> {
    let local = options.local.or_else(novo_storage::profile::data_local_dir);
    let roaming = options.roaming.or_else(novo_storage::profile::data_dir);
    let mut sweep = Sweep {
        dry_run: options.dry_run,
        files: Vec::new(),
        failed: Vec::new(),
    };
    if let Some(local) = local {
        sweep.local(&local.join("KoperCAD"));
    }
    if let Some(roaming) = roaming {
        // The earlier name's roaming folder stays behind when the move fell back to a copy.
        sweep.roaming(&roaming.join("KoperCAD"));
        sweep.roaming(&roaming.join("NovoElectric"));
    }
    let verb = if options.dry_run {
        "would remove"
    } else {
        "removed"
    };
    for file in &sweep.files {
        let _ = writeln!(out, "{verb} {}", file.display());
    }
    for file in &sweep.failed {
        let _ = writeln!(out, "could not remove {}", file.display());
    }
    let _ = writeln!(out, "{verb} {} files", sweep.files.len());
    Ok(if sweep.failed.is_empty() {
        crate::exit::OK
    } else {
        crate::exit::WRITE
    })
}

struct Sweep {
    dry_run: bool,
    files: Vec<PathBuf>,
    failed: Vec<PathBuf>,
}

/// A real folder, not a link or junction to one.
fn real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

fn ends(name: &str, suffixes: &[&str]) -> bool {
    let name = name.to_ascii_lowercase();
    suffixes.iter().any(|s| name.ends_with(s))
}

/// `kopercad.log`, `kopercad.2.log`, `crash-<when>.txt`, `crash-pending.txt`, and the two notes
/// of the start check.
fn is_log(name: &str) -> bool {
    name == "graphics-avoid.txt"
        || name == "start-pending.txt"
        || (name.starts_with("kopercad.") && name.ends_with(".log"))
        || (name.starts_with("crash-") && name.ends_with(".txt"))
}

impl Sweep {
    /// What is in a real folder. One that cannot be read counts as not removed.
    fn entries(&mut self, dir: &Path) -> Vec<(PathBuf, String)> {
        if !real_dir(dir) {
            return Vec::new();
        }
        let Ok(read) = fs::read_dir(dir) else {
            self.failed.push(dir.to_path_buf());
            return Vec::new();
        };
        read.flatten()
            .filter_map(|e| Some((e.path(), e.file_name().to_str()?.to_owned())))
            .collect()
    }

    fn file(&mut self, path: &Path) {
        let is_project = path
            .extension()
            .is_some_and(novo_storage::is_project_extension);
        if is_project || !fs::symlink_metadata(path).is_ok_and(|m| m.is_file()) {
            return;
        }
        if self.dry_run || fs::remove_file(path).is_ok() {
            self.files.push(path.to_path_buf());
        } else {
            self.failed.push(path.to_path_buf());
        }
    }

    fn named(&mut self, dir: &Path, names: &[&str]) {
        if real_dir(dir) {
            for name in names {
                self.file(&dir.join(name));
            }
        }
    }

    /// The files in `dir` that `ours` accepts, and in its subfolders when `deep`; then the
    /// folders that are left empty.
    fn matching(&mut self, dir: &Path, deep: bool, ours: &dyn Fn(&str) -> bool) {
        for (path, name) in self.entries(dir) {
            if deep && real_dir(&path) {
                self.matching(&path, deep, ours);
            } else if ours(&name) {
                self.file(&path);
            }
        }
        self.prune(dir);
    }

    /// Removes a folder only when nothing is in it.
    fn prune(&self, dir: &Path) {
        if !self.dry_run && real_dir(dir) {
            let _ = fs::remove_dir(dir);
        }
    }

    fn local(&mut self, root: &Path) {
        if !real_dir(root) {
            return;
        }
        self.matching(&root.join("logs"), false, &is_log);
        self.named(&root.join("ai"), &["api-key", "usage.json"]);
        self.prune(&root.join("ai"));
        self.matching(&root.join("dwg"), false, &|n| ends(n, &[".dxf"]));

        let cache = root.join("cache");
        if real_dir(&cache) {
            self.matching(&cache.join("start-preview"), false, &|n| {
                ends(n, &[".kcprev", ".tmp"])
            });
            self.matching(&cache.join("meshes"), false, &|n| {
                ends(n, &[".kmsh", ".tmp"])
            });
            self.matching(&cache.join("traceparts"), true, &|n| {
                n == "index.json" || ends(n, &[".stp", ".step", ".source.json", ".partial", ".tmp"])
            });
            self.prune(&cache);
        }

        // A catalogue package left behind when the program stopped while installing it.
        self.matching(&root.join("downloads"), false, &|n| {
            n.starts_with("catalogue-") && ends(n, &[".kcaddon"])
        });
        self.addons(&root.join("addons"));
        self.browser(&root.join("browser"));
        // recovery, untitled projects, keys and tools are not listed, so they stay.
        self.prune(root);
    }

    fn roaming(&mut self, root: &Path) {
        if !real_dir(root) {
            return;
        }
        // Only what a new install brings back or starts over: settings, the saved
        // TraceParts key, and the one file the program writes for a lesson.
        self.named(
            root,
            &[
                "traceparts.json",
                "traceparts.json.tmp",
                "keymap.txt",
                "app.ron",
            ],
        );
        self.named(&root.join("data"), &["app.ron"]);
        self.prune(&root.join("data"));
        self.matching(&root.join("lesson-files"), false, &|n| {
            n == "3RT2016-1AP01-practice.stp"
        });
        // Everything the person made stays: parts, maker aliases and part reviews, macros,
        // custom devices, report designs, controller profiles, crane configurations,
        // enclosure and cooling lists, placing rules, pin templates, the ETIM model they
        // read in, lesson progress and drawings, their lessons, cogs and fonts, and which cogs they trust.
        self.prune(root);
    }

    /// Installed add-ons: exactly the files each version's manifest names.
    fn addons(&mut self, root: &Path) {
        if !real_dir(root) {
            return;
        }
        for (addon, _) in self.entries(root) {
            for (version, _) in self.entries(&addon) {
                self.addon_version(&version);
            }
            self.prune(&addon);
        }
        self.named(
            root,
            &["registry.toml", "registry.toml.damaged", "registry.lock"],
        );
        self.prune(root);
    }

    fn addon_version(&mut self, dir: &Path) {
        if !real_dir(dir) {
            return;
        }
        // Without a readable manifest nobody can say which files are the add-on's.
        let Some(manifest) = fs::read(dir.join("manifest.toml"))
            .ok()
            .and_then(|bytes| Manifest::parse(&bytes).ok())
        else {
            return;
        };
        let mut folders = Vec::new();
        for name in manifest.files.keys() {
            let relative = Path::new(name);
            if !relative
                .components()
                .all(|c| matches!(c, Component::Normal(n) if n != OsStr::new("..")))
            {
                continue;
            }
            // Every folder on the way must be a real one, so a junction is not walked through.
            let parents: Vec<PathBuf> = relative
                .ancestors()
                .skip(1)
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| dir.join(p))
                .collect();
            if parents.iter().all(|p| real_dir(p)) {
                self.file(&dir.join(relative));
                folders.extend(parents);
            }
        }
        self.named(dir, &["manifest.toml", "signature"]);
        folders.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
        folders.dedup();
        for folder in folders {
            self.prune(&folder);
        }
        self.prune(dir);
    }

    /// The in-app supplier browser: its own sign-in profiles go, downloads stay.
    fn browser(&mut self, root: &Path) {
        if !real_dir(root) {
            return;
        }
        let profiles = root.join("profile");
        // The browser engine writes hundreds of files of its own below a profile folder.
        for (profile, _) in self.entries(&profiles) {
            self.matching(&profile, true, &|_| true);
        }
        self.prune(&profiles);
        self.prune(&root.join("landing"));
        self.prune(root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, relative: &str) -> PathBuf {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "x").unwrap();
        path
    }

    fn remove(local: &Path, roaming: &Path, dry_run: bool) -> i32 {
        let options = Options {
            local: Some(local.to_path_buf()),
            roaming: Some(roaming.to_path_buf()),
            dry_run,
        };
        run(options, &mut Vec::new()).ok().unwrap()
    }

    const OURS_LOCAL: &[&str] = &[
        "KoperCAD/logs/kopercad.log",
        "KoperCAD/logs/kopercad.1.log",
        "KoperCAD/logs/crash-20260101.txt",
        "KoperCAD/ai/api-key",
        "KoperCAD/ai/usage.json",
        "KoperCAD/dwg/plan.dxf",
        "KoperCAD/cache/start-preview/a.kcprev",
        "KoperCAD/cache/meshes/a.kmsh",
        "KoperCAD/cache/traceparts/index.json",
        "KoperCAD/cache/traceparts/P1/P1-abc.step",
        "KoperCAD/cache/traceparts/P1/P1-abc.source.json",
        "KoperCAD/downloads/catalogue-123.kcaddon",
        "KoperCAD/addons/registry.toml",
        "KoperCAD/logs/graphics-avoid.txt",
        "KoperCAD/logs/start-pending.txt",
        "KoperCAD/cache/start-preview/a.tmp",
        "KoperCAD/cache/traceparts/P1/P1-abc.tmp",
        "KoperCAD/browser/profile/maker/Cookies/data",
    ];

    const OURS_ROAMING: &[&str] = &[
        "KoperCAD/data/app.ron",
        "KoperCAD/app.ron",
        "KoperCAD/keymap.txt",
        "KoperCAD/lesson-files/3RT2016-1AP01-practice.stp",
        "KoperCAD/traceparts.json",
        "KoperCAD/traceparts.json.tmp",
        "NovoElectric/app.ron",
    ];

    /// What the person made. A new install does not bring any of it back.
    const MADE_BY_THE_PERSON: &[&str] = &[
        "KoperCAD/parts.json",
        "KoperCAD/cogs/trusted.txt",
        "KoperCAD/maker-aliases.json",
        "KoperCAD/parts-review.json",
        "KoperCAD/place-rules.txt",
        "KoperCAD/pin-templates.toml",
        "KoperCAD/enclosures.csv",
        "KoperCAD/cooling.csv",
        "KoperCAD/learn.json",
        "KoperCAD/Macros/motors/dol.kcmacro",
        "KoperCAD/Macros/.installed-starters",
        "KoperCAD/Macros/.installed-circuits",
        "KoperCAD/lesson-drawings/first-circuit.json",
        "KoperCAD/etim/etim-model.json",
        "KoperCAD/templates/bom.kdt.json",
        "KoperCAD/symbols/custom/relay.toml",
        "KoperCAD/crane-configurations/a.json",
        "KoperCAD/controllers/a.controller.toml",
        "KoperCAD/controllers/a.bindings.csv",
        "NovoElectric/parts.json",
    ];

    /// A file of someone else's, and a project of the person's, in every folder we clean.
    fn theirs(local: &Path, roaming: &Path) -> Vec<PathBuf> {
        let mut kept: Vec<PathBuf> = MADE_BY_THE_PERSON.iter().map(|f| put(roaming, f)).collect();
        let folders = [
            (local, "KoperCAD"),
            (local, "KoperCAD/logs"),
            (local, "KoperCAD/ai"),
            (local, "KoperCAD/dwg"),
            (local, "KoperCAD/downloads"),
            (local, "KoperCAD/cache"),
            (local, "KoperCAD/cache/start-preview"),
            (local, "KoperCAD/cache/meshes"),
            (local, "KoperCAD/cache/traceparts"),
            (local, "KoperCAD/addons"),
            (local, "KoperCAD/browser"),
            (local, "KoperCAD/browser/landing/maker"),
            (local, "NovoElectric"),
            (local, "NovoElectric/tools/bin"),
            (roaming, "KoperCAD"),
            (roaming, "KoperCAD/data"),
            (roaming, "KoperCAD/Macros"),
            (roaming, "KoperCAD/lesson-drawings"),
            (roaming, "KoperCAD/lesson-files"),
            (roaming, "KoperCAD/etim"),
            (roaming, "KoperCAD/templates"),
            (roaming, "KoperCAD/symbols"),
            (roaming, "KoperCAD/crane-configurations"),
            (roaming, "KoperCAD/controllers"),
            (roaming, "KoperCAD/cogs"),
            (roaming, "NovoElectric"),
        ];
        for (base, folder) in folders {
            kept.push(put(base, &format!("{folder}/not-ours.bin")));
            kept.push(put(base, &format!("{folder}/My plant.kopercad")));
            kept.push(put(base, &format!("{folder}/Old plant.novo")));
        }
        // What holds work or cannot be made again.
        for kept_ours in [
            "KoperCAD/recovery/a.autosave",
            "KoperCAD/keys/koper.key",
            "KoperCAD/tools/libredwg/dwg2dxf.exe",
            "KoperCAD/addons/trusted-keys.toml",
            "KoperCAD/browser/suppliers.json",
            "NovoElectric/untitled/untitled-1.kopercad",
            "NovoElectric/logs/kopercad.log",
        ] {
            kept.push(put(local, kept_ours));
        }
        for kept_ours in [
            "KoperCAD/fonts/mine.ttf",
            "KoperCAD/protection-tables.json",
            "KoperCAD/words.txt",
            "KoperCAD/lessons/mine/lesson.toml",
            "KoperCAD/cogs/mine.cog.toml",
            "KoperCAD/library/cad-links.json",
        ] {
            kept.push(put(roaming, kept_ours));
        }
        // Folders cleaned one level deep: a file in a folder of the person's below them stays,
        // whatever it is called.
        for (folder, name) in [
            ("KoperCAD/logs", "kopercad.log"),
            ("KoperCAD/dwg", "plan.dxf"),
            ("KoperCAD/downloads", "catalogue-1.kcaddon"),
            ("KoperCAD/cache/start-preview", "a.kcprev"),
            ("KoperCAD/cache/meshes", "a.kmsh"),
        ] {
            kept.push(put(local, &format!("{folder}/mine/{name}")));
        }
        for (folder, name) in [
            ("KoperCAD/lesson-drawings", "a.json"),
            ("KoperCAD/lesson-files", "3RT2016-1AP01-practice.stp"),
            ("KoperCAD/etim", "etim-model.json"),
            ("KoperCAD/templates", "bom.kdt.json"),
            ("KoperCAD/crane-configurations", "a.json"),
            ("KoperCAD/controllers", "a.controller.toml"),
        ] {
            kept.push(put(roaming, &format!("{folder}/mine/{name}")));
        }
        // Names that match only half of what KoperCAD writes.
        for kept_ours in [
            "KoperCAD/logs/other.log",
            "KoperCAD/logs/notes.txt",
            "KoperCAD/downloads/mine.kcaddon",
        ] {
            kept.push(put(local, kept_ours));
        }
        kept
    }

    #[test]
    fn only_what_kopercad_made_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let (local, roaming) = (dir.path().join("Local"), dir.path().join("Roaming"));
        let ours: Vec<PathBuf> = OURS_LOCAL
            .iter()
            .map(|f| put(&local, f))
            .chain(OURS_ROAMING.iter().map(|f| put(&roaming, f)))
            .collect();
        let kept = theirs(&local, &roaming);

        assert_eq!(remove(&local, &roaming, true), 0);
        assert!(ours.iter().chain(&kept).all(|f| f.is_file()), "a dry run");

        assert_eq!(remove(&local, &roaming, false), 0);
        for file in &ours {
            assert!(!file.exists(), "left behind: {}", file.display());
        }
        for file in &kept {
            assert!(file.is_file(), "removed: {}", file.display());
        }
    }

    #[test]
    fn an_add_on_loses_only_the_files_its_manifest_names() {
        let dir = tempfile::tempdir().unwrap();
        let (local, roaming) = (dir.path().join("Local"), dir.path().join("Roaming"));
        let version = local.join("KoperCAD/addons/demo/1.0.0");
        let hash = "0".repeat(64);
        let manifest = format!(
            "[addon]\nid = \"demo\"\nname = \"Demo\"\nversion = \"1.0.0\"\n\
             publisher = \"Test\"\ndescription = \"Demo\"\nrequires_app = \">=0.1.0\"\n\
             api_version = 3\nlicense = \"MIT\"\npermissions = []\n\n\
             [files]\n\"data/a.toml\" = \"{hash}\"\n\"icons/i.png\" = \"{hash}\"\n"
        );
        assert!(Manifest::parse(manifest.as_bytes()).is_ok());
        let listed = put(&version, "data/a.toml");
        put(&version, "icons/i.png");
        let unknown = put(&version, "data/mine.txt");
        let project = put(&version, "examples/mine.kopercad");
        fs::write(version.join("manifest.toml"), manifest).unwrap();
        assert_eq!(remove(&local, &roaming, false), 0);
        assert!(!listed.exists() && unknown.is_file() && project.is_file());
        assert!(!version.join("icons").exists(), "an emptied folder goes");
    }

    #[test]
    fn an_empty_folder_goes_only_when_files_are_really_removed() {
        let dir = tempfile::tempdir().unwrap();
        let (local, roaming) = (dir.path().join("Local"), dir.path().join("Roaming"));
        let empty = roaming.join("KoperCAD/lesson-files");
        fs::create_dir_all(&empty).unwrap();
        assert_eq!(remove(&local, &roaming, true), 0);
        assert!(empty.is_dir(), "a dry run");
        assert_eq!(remove(&local, &roaming, false), 0);
        assert!(!empty.exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_another_folder_is_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let (local, roaming) = (dir.path().join("Local"), dir.path().join("Roaming"));
        let elsewhere = put(dir.path(), "elsewhere/3RT2016-1AP01-practice.stp");
        fs::create_dir_all(roaming.join("KoperCAD")).unwrap();
        std::os::unix::fs::symlink(
            elsewhere.parent().unwrap(),
            roaming.join("KoperCAD/lesson-files"),
        )
        .unwrap();
        assert_eq!(remove(&local, &roaming, false), 0);
        assert!(elsewhere.is_file());
    }

    /// A junction is what a Windows user can make without admin rights, so it is what a moved
    /// or shared folder usually is.
    #[cfg(windows)]
    #[test]
    fn a_junction_to_another_folder_is_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let (local, roaming) = (dir.path().join("Local"), dir.path().join("Roaming"));
        // Each junction sits where the file behind it has a name that would be removed. Below a
        // browser profile every name is.
        let cases = [
            (
                &roaming,
                "KoperCAD/lesson-files",
                "3RT2016-1AP01-practice.stp",
            ),
            (&local, "KoperCAD/logs", "kopercad.log"),
            (&local, "KoperCAD/cache/traceparts/P1", "P1.step"),
            (
                &local,
                "KoperCAD/browser/profile/maker/linked",
                "letter.docx",
            ),
            (&local, "KoperCAD/browser/profile/other", "letter.docx"),
        ];
        let mut behind = Vec::new();
        for (number, (base, link, name)) in cases.into_iter().enumerate() {
            let target = dir.path().join(format!("elsewhere{number}"));
            let file = put(&target, name);
            let link = link
                .split('/')
                .fold(base.clone(), |path, part| path.join(part));
            fs::create_dir_all(link.parent().unwrap()).unwrap();
            let made = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&link)
                .arg(&target)
                .output()
                .unwrap();
            assert!(made.status.success(), "mklink /J: {made:?}");
            assert!(link.join(name).is_file(), "the junction leads to the file");
            behind.push(file);
        }
        assert_eq!(remove(&local, &roaming, false), 0);
        for file in &behind {
            assert!(file.is_file(), "removed: {}", file.display());
        }
    }
}
