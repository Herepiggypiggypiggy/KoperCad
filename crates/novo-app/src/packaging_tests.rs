//! The Windows installer script is checked on every platform: the no-admin
//! rule is a hard requirement and the installer itself can only be run on
//! Windows, so its text is held to the rule here.

fn script() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packaging/windows/novoelectric.iss"
    );
    std::fs::read_to_string(path).expect("the installer script is in the repository")
}

/// Lines with comments removed, in lower case.
fn code_lines(s: &str) -> Vec<String> {
    s.lines()
        .filter(|l| !l.trim_start().starts_with(';'))
        .map(|l| l.to_lowercase())
        .collect()
}

#[test]
fn the_installer_asks_for_no_admin_rights() {
    let lines = code_lines(&script());
    assert!(
        lines
            .iter()
            .any(|l| l.trim() == "privilegesrequired=lowest")
    );
    for bad in [
        "privilegesrequired=admin",
        "poweruserdialog",
        "{pf}",
        "{pf32}",
        "{pf64}",
        "{commonappdata}",
        "{commondesktop}",
        "{commonprograms}",
        "{commonstartmenu}",
        "{commonstartup}",
        "{commonpf}",
        "{commonpf32}",
        "{commonpf64}",
        "{commoncf}",
        "{commoncf32}",
        "{commoncf64}",
        "{commonfonts}",
        "{commondocs}",
        "{cf}",
        "{cf32}",
        "{cf64}",
        "{fonts}",
        "{sd}",
        // {auto...} and HKA pick a machine-wide place when the installer runs as admin.
        "{autopf}",
        "{autopf32}",
        "{autopf64}",
        "{autocf}",
        "{autocf32}",
        "{autocf64}",
        "{autoappdata}",
        "{autodesktop}",
        "{autoprograms}",
        "{autostartmenu}",
        "{autostartup}",
        "{autofonts}",
        "{autodocs}",
        "root: hka",
        "{win}",
        "{sys}",
        "hklm",
        "hkcr",
        "runasoriginaluser",
    ] {
        assert!(
            !lines.iter().any(|l| l.contains(bad)),
            "the installer script uses {bad}"
        );
    }
}

#[test]
fn files_go_under_the_users_profile() {
    let lines = code_lines(&script());
    let dir = lines
        .iter()
        .find(|l| l.starts_with("defaultdirname="))
        .expect("a default folder");
    assert!(dir.contains("{localappdata}"), "{dir}");
    // The folder question is skipped, so no one can pick Program Files.
    assert!(lines.iter().any(|l| l.trim() == "disabledirpage=yes"));
}

#[test]
fn both_project_extensions_open_and_older_installs_are_cleaned() {
    let s = script();
    assert!(s.contains(r#"Subkey: "Software\Classes\.kopercad""#));
    assert!(s.contains(r#"Subkey: "Software\Classes\.novo""#));
    assert!(s.contains("ChangesAssociations=yes"));
    // Every registry line is per-user and removed again on uninstall.
    for l in s.lines().filter(|l| l.starts_with("Root:")) {
        assert!(l.starts_with("Root: HKCU;"), "{l}");
    }
    assert!(s.contains(r#"Name: "{userprograms}\{#OldAppName}.lnk""#));
}

#[test]
fn an_update_over_a_running_copy_closes_it_and_the_user_data_survives_uninstall() {
    let s = script();
    assert!(s.contains("CloseApplications=yes"));
    // The uninstall question defaults to No and never touches projects.
    assert!(s.contains("MB_DEFBUTTON2"));
    assert!(!s.contains("Documents"));
}

#[test]
fn uninstall_leaves_no_empty_file_type_keys_and_clears_the_old_name_folders() {
    let s = script();
    for ext in [".kopercad", ".novo"] {
        let line = s
            .lines()
            .find(|l| l.contains(&format!(r#"Classes\{ext}""#)))
            .expect(ext);
        assert!(line.contains("uninsdeletekeyifempty"), "{line}");
    }
}

#[test]
fn removing_user_data_never_deletes_a_folder_tree() {
    let s = script();
    // The data folders can hold projects and files that are not ours; only the program's own
    // tool, which knows its files by name, removes anything there.
    assert!(!s.contains("DelTree("));
    assert!(!s.contains("Type: filesandordirs"));
    assert!(s.contains("remove-user-data --local"));
    assert!(s.contains("(not UninstallSilent) and HasUserData"));
    assert!(s.contains("{userappdata}\\{#OldAppName}"));
}

#[test]
fn a_running_program_is_closed_before_install_and_uninstall() {
    // The Restart Manager cannot close the window (hardware test KC-14). Only
    // the copy in the install folder is closed, never a portable copy.
    let s = script();
    assert!(s.contains("function PrepareToInstall"));
    assert!(s.contains("function InitializeUninstall"));
    assert!(s.contains("CloseMainWindow"));
    // WizardSilent is Setup-only: the uninstaller must read UninstallSilent.
    assert!(s.contains("CloseRunningApp(WizardSilent)"));
    assert!(s.contains("CloseRunningApp(UninstallSilent)"));
    assert!(s.contains("{app}"));
    assert!(
        !s.contains("taskkill"),
        "match on the install path, not the image name"
    );
}

fn repo_file(relative: &str) -> String {
    let path = format!("{}/../../{relative}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Non-comment lines of a workflow or a script (`#` comments removed).
fn code_of(text: &str) -> String {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_experimental_zip_has_launchers_readmes_and_one_copy_of_the_program() {
    let workflow = code_of(&repo_file(".github/workflows/experimental.yml"));
    let package = workflow
        .split("- name: Package")
        .nth(1)
        .and_then(|rest| rest.split("- uses: actions/upload-artifact").next())
        .expect("the Package step");
    for shipped in [
        "target/release/kopercad.exe",
        "target/release/kopercad-cli.exe",
        "packaging/windows/portable/run.cmd",
        "packaging/windows/portable/run-safe-graphics.cmd",
        "packaging/windows/experimental/README-EXPERIMENTAL.txt",
        "docs/TESTER-README.md",
    ] {
        assert!(package.contains(shipped), "the zip does not get {shipped}");
    }
    // 74 MB each: a second copy of the program and the stress demo stay out.
    assert!(!package.contains("dist/novoelectric.exe"));
    assert!(!package.contains("dist/canvas-demo.exe"));
    assert!(package.contains("out/canvas-demo.exe"));
    // A portable marker would send data to the folder the launcher replaces.
    assert!(!package.contains("kopercad.portable"));
    for file in [
        "packaging/windows/portable/run.cmd",
        "packaging/windows/portable/run-safe-graphics.cmd",
        "packaging/windows/experimental/README-EXPERIMENTAL.txt",
    ] {
        assert!(!repo_file(file).trim().is_empty(), "{file} is empty");
    }
    assert!(
        repo_file("packaging/windows/portable/run-safe-graphics.cmd").contains("--safe-graphics")
    );
    // The branch for `git clone` users gets its own safe graphics launcher (the build is
    // unpacked into app\\ there) and the whole zip, not the 98.6 MB bare exe.
    assert!(workflow.contains("packaging/latest-build/run-safe-graphics.cmd"));
    assert!(workflow.contains("stage/kopercad-latest.zip"));
    let branch_launcher = repo_file("packaging/latest-build/run-safe-graphics.cmd");
    assert!(
        branch_launcher.contains("app\\kopercad.exe")
            && branch_launcher.contains("--safe-graphics")
    );
}

#[test]
fn the_launcher_scripts_need_no_github_sign_in() {
    // The repository is public: no `gh`, no token, no `gh auth`.
    for script in [
        "scripts/run-latest.ps1",
        "scripts/setup-new-pc.ps1",
        "scripts/build-local.ps1",
    ] {
        let code = code_of(&repo_file(script));
        for needle in ["gh.exe", "gh auth", "Bearer", "Get-Command gh"] {
            assert!(
                !code.contains(needle),
                "{script} still uses {needle:?}, which needs a GitHub sign-in"
            );
        }
        // The command `gh` as a word ("through " must not count).
        let word_gh = code
            .match_indices("gh ")
            .any(|(i, _)| !code[..i].ends_with(|c: char| c.is_alphanumeric()));
        assert!(!word_gh, "{script} still calls the GitHub CLI");
    }
    let run = repo_file("scripts/run-latest.ps1");
    assert!(run.contains("releases/download/experimental"));
}

#[test]
fn the_old_file_type_is_removed_only_with_the_new_one_and_the_lock_check_always_runs() {
    let lines = code_lines(&script());
    // Without the file-type task `.novo` still points at the old ProgID: deleting it would
    // strip the icon and open-with from every .novo file (INS B11).
    let old = lines
        .iter()
        .find(|l| {
            l.contains("deletekey") && l.contains(".project") && !l.contains("kopercad.project")
        })
        .expect("the old ProgID is removed");
    assert!(old.contains("tasks: associate"), "{old}");
    // The lock check runs after the close step whether or not PowerShell worked, and covers
    // the command-line tool too (INS B2).
    let text = script();
    assert!(text.contains("while AppIsLocked do"));
    assert!(text.contains("FileIsLocked('kopercad-cli.exe')"));
    // A file still held just after the close is waited for, and a running exe, which Windows
    // lets anyone rename, is still found.
    assert!(text.contains("while AppIsLocked and (Tries < 20) do"));
    assert!(text.contains("fmOpenReadWrite or fmShareExclusive"));
    assert!(!text.contains("if CloseWorked then\n    Exit;"));
}

#[test]
fn no_script_line_starts_with_a_hash_that_is_not_a_preprocessor_directive() {
    // Inno's preprocessor reads every line that starts with "#" as a directive, so a Pascal
    // line continued with `#13#10` at its start breaks the build ("Unknown preprocessor
    // directive"). Keep `#13#10` at the end of a line.
    for line in script().lines() {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix('#') {
            let word: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphabetic())
                .collect();
            assert!(
                [
                    "define", "if", "ifdef", "ifndef", "else", "endif", "include", "pragma",
                    "error", "emit", "undef", "elif", "ifexist", "ifnexist", "sub", "endsub",
                    "for", "endfor", "insert", "expr", "dim", "file", "preproc",
                ]
                .contains(&word.as_str()),
                "a line starts with # but is no directive: {line}"
            );
        }
    }
}

#[test]
fn the_launcher_replaces_itself_and_never_fails_silently() {
    // A launcher copy from October kept looking for novoelectric.exe after the rename and
    // failed with a blank icon. The launcher now refreshes itself and the shortcuts, and every
    // failure to start shows a message box.
    let run = repo_file("scripts/run-latest.ps1");
    let code = code_of(&run);
    assert!(code.contains("$LauncherVersion = "));
    assert!(code.contains("function Update-Launcher"));
    assert!(code.contains("function Update-Shortcuts"));
    assert!(code.contains("$ReleaseUrl/run-latest.ps1"));
    // Both exe names, and a message instead of a silent exit when neither exists.
    assert!(code.contains("'kopercad.exe', 'novoelectric.exe'"));
    assert!(code.contains("neither kopercad.exe nor novoelectric.exe"));
    let start = code
        .find("Start-Process -FilePath $exe")
        .expect("starts the exe");
    assert!(
        code[start..].contains("catch"),
        "a failed start must be reported"
    );
    // A downloaded launcher must parse before it replaces the working one, and the running
    // file is replaced last.
    assert!(code.contains("Parser]::ParseFile"));
    let builder = code
        .find("Copy-Item -Force $newBuilder")
        .expect("copies the builder");
    let launcher = code
        .find("Copy-Item -Force $newLauncher")
        .expect("copies the launcher");
    assert!(builder < launcher);
    // The scratch folder is removed in a finally, so a failed download leaves nothing behind.
    let update = &code[code.find("function Update-Launcher").expect("function")..];
    assert!(update.contains("finally") && update.contains("Remove-Item -Recurse -Force $scratch"));
    // The installer script reuses the launcher's shortcut code (one implementation).
    let install = repo_file("scripts/install-desktop-shortcut.ps1");
    assert!(install.contains("-RefreshShortcutsOnly"));
    // The release carries both files the launcher fetches.
    let workflow = repo_file(".github/workflows/experimental.yml");
    assert!(workflow.contains("out/run-latest.ps1") && workflow.contains("out/build-local.ps1"));
}
