//! The QA scenario every example gets for the G-visual gate: open it from the command palette, look
//! at the first page, the cabinet, the 3D view and the live view, with `check_layout` at each stop.
//! `kopercad-cli example scenario <id> --number N` prints it; the scenario number must be unique
//! (`qa/scenarios/numbers-alias.txt`). Run it at 1366x768 and 1920x1080 for the PR evidence.

use super::ExampleSpec;

/// The scenario text. `label` is the palette text of the opening command (`Action::label`).
pub fn scenario(spec: &ExampleSpec, label: &str) -> String {
    let short: String = spec
        .id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    // The page bar shortens a long project name ("Pump station..."), so the check names the part
    // before the "(example)" suffix.
    let shown = spec.name.split(" (").next().unwrap_or(spec.name);
    // The palette closes on Enter, so the name on screen is the opened project's. A command that
    // matched nothing leaves the starter open, and the starter is what this line refuses.
    let not_starter = if spec.id == "motor-starter" {
        ""
    } else {
        "expect_not \"Motor starter (example)\"\n"
    };
    let mut s = format!(
        "@title Example gate: {}\n@area Examples\n@env KOPERCAD_MENU_NAMES=1\n\
         # G-visual of docs/examples/PIPELINE.md: first page, cabinet, 3D and live view, layout checked at each stop.\n\
         fresh\nwait 10\nopen_starter_example\nwait 20\n\
         key ctrl+k\nwait 6\ntext {label}\nwait 8\nkey Enter\nwait 40\n\
         expect \"{shown}\"\n{not_starter}shot {short}-first-view\ncheck_blank {short}-first-view\ncheck_layout\n",
        spec.name
    );
    if spec.cabinet.is_some() {
        s.push_str(&format!(
            "click_text \"Cabinet\"\nwait 20\nshot {short}-cabinet\ncheck_blank {short}-cabinet\ncheck_layout\n\
             click_text \"3D\"\nwait 30\nshot {short}-3d\ncheck_layout\n\
             click_text \"Schematic\"\nwait 15\n"
        ));
    }
    s.push_str(&format!(
        "key shift+l\nwait 20\nshot {short}-live\ncheck_layout\n"
    ));
    s
}

/// The file name for the scenario: `<number>-gallery-<id>.qa`.
pub fn scenario_file_name(spec: &ExampleSpec, number: u32) -> String {
    format!("{number}-gallery-{}.qa", spec.id)
}
