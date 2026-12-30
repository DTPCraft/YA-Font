//! The app's name: what people see, and what its program, ids and folders are called.
//!
//! The app was called FontCraft before; folders it made under that name are kept where they
//! already exist (`folder_in`), so a person's settings, libraries and downloads stay where they
//! are, and new installs use the new name.

use std::path::{Path, PathBuf};

/// The name people see (windows, menus, notices, installers).
pub const NAME: &str = "YA! Font";
/// The name where only letters and digits fit (Linux package and program, file names).
#[cfg_attr(any(target_os = "android", target_os = "ios"), allow(dead_code))]
pub const ID: &str = "yafont";
// The id systems know it by, `app.yafont`, is written where each system reads it: the Info.plist
// files (packaging/macos, packaging/ipados, and the one build.rs puts into the macOS program),
// android/Cargo.toml and the login item (background.rs).
/// Its folders' name (data, caches, libraries, fonts it turns on).
pub const FOLDER: &str = "YA! Font";
/// The folders' name before the app was renamed.
pub const OLD_FOLDER: &str = "FontCraft";

/// This build (asked for on 2026-12-29): the stage (A Alfa, B Beta, R release candidate, F the
/// final version), the day it was made (year, month, day) and, after the dash, which build of that
/// day it is: `A20261229-1`. It is kept in BUILD.txt, which every build reads (this program,
/// build.rs, the installers' scripts, GitHub's builds), so a version shows the same everywhere;
/// packaging/next-build.sh moves it on for each new build.
pub const BUILD: &str = include_str!("../BUILD.txt");

/// The build without the line's end.
pub fn build() -> &'static str {
    BUILD.trim()
}

/// The version as people read it: the package's without a last `.0` ("1.0" for 1.0.0).
pub fn version() -> &'static str {
    let v = env!("CARGO_PKG_VERSION");
    v.strip_suffix(".0").filter(|s| s.contains('.')).unwrap_or(v)
}

/// The version with its build, as the About window and `--version` show it: "1.0 (Build
/// A20261229-1)".
pub fn version_label() -> String {
    format!("{} (Build {})", version(), build())
}

/// The app's folder inside `parent`: the one under the earlier name when only that one exists
/// (nothing is moved), else the one under the current name.
pub fn folder_in(parent: &Path) -> PathBuf {
    let new = parent.join(FOLDER);
    let old = parent.join(OLD_FOLDER);
    if !new.exists() && old.exists() {
        old
    } else {
        new
    }
}

#[cfg(test)]
mod tests {
    /// The build is a stage letter, the day and the day's count: A20261229-1.
    #[test]
    fn the_build_reads_as_asked() {
        let b = super::build();
        let (day, count) = b[1..].split_once('-').expect("A<day>-<n>");
        assert!(matches!(&b[..1], "A" | "B" | "R" | "F"), "{b}");
        assert!(day.len() == 8 && day.chars().all(|c| c.is_ascii_digit()), "{b}");
        assert!(count.parse::<u32>().is_ok_and(|n| n >= 1), "{b}");
        assert_eq!(super::version(), "1.0");
        assert_eq!(super::version_label(), format!("1.0 (Build {b})"));
    }

    #[test]
    fn keeps_an_existing_folder_under_the_earlier_name() {
        let base = std::env::temp_dir().join(format!("yafont-brand-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&base);
        assert_eq!(super::folder_in(&base), base.join(super::FOLDER));
        let _ = std::fs::create_dir_all(base.join(super::OLD_FOLDER));
        assert_eq!(super::folder_in(&base), base.join(super::OLD_FOLDER));
        let _ = std::fs::create_dir_all(base.join(super::FOLDER));
        assert_eq!(super::folder_in(&base), base.join(super::FOLDER));
        let _ = std::fs::remove_dir_all(&base);
    }
}
