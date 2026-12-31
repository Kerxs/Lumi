//! Windows' own programs are started by their full System32 path
//! (`system_exe`). A bare name makes Windows look in the exe's own folder first — for the setup
//! program that is the Downloads folder, where a file with that name could be waiting.
//! Linux-only calls are marked `// Linux: PATH only`: there a bare name is looked up in PATH only,
//! never in the program's own folder.

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n != "target") {
                rust_files(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

#[test]
fn no_program_is_started_by_a_bare_name() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    let mut files = Vec::new();
    rust_files(&crates, &mut files);
    assert!(files.len() > 50, "{}", crates.display());
    let literal = regex::Regex::new(r#"Command::new\(\s*""#).unwrap();
    let system = regex::Regex::new(
        r#"(?i)Command::new\(\s*(?:"|&?)(powershell|cmd|tasklist|taskkill|netstat|ping|reg|rundll32|explorer|wmic|schtasks)(\.exe)?\b"#,
    )
    .unwrap();
    let mut bad = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        for (i, line) in text.lines().enumerate() {
            if (literal.is_match(line) || system.is_match(line)) && !line.contains("// Linux: PATH only") {
                bad.push(format!("{}:{}: {}", f.display(), i + 1, line.trim()));
            }
        }
    }
    assert!(bad.is_empty(), "start these through system_exe():\n{}", bad.join("\n"));
}

#[cfg(windows)]
#[test]
fn system_exe_is_in_system32() {
    for name in ["powershell", "cmd", "ping"] {
        let p = xxt_winsetup::system_exe(name).display().to_string().to_lowercase();
        assert!(p.contains(r"\system32\") && p.ends_with(".exe"), "{p}");
    }
}

/// What lies over a row takes its clicks: with the row's own area on top, the delete button of a saved
/// service chose the service instead.
#[test]
fn the_buttons_of_a_row_lie_over_the_row() {
    let ui = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("xxt-desktop/ui");
    for (file, row, button) in [
        ("dialogs.slint", "Ctl.picker-choose(", "Ctl.remove-custom("),
        ("settings.slint", "Ctl.pick-model(", "Ctl.toggle-model("),
    ] {
        let text = std::fs::read_to_string(ui.join(file)).unwrap();
        let at = |what: &str| text.find(what).unwrap_or_else(|| panic!("{what} is not in {file}"));
        assert!(at(row) < at(button), "{file}: {button} is under the row");
    }
}
