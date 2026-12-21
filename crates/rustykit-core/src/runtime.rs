use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BinarySource {
    Override,
    Bundled,
    Managed,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinaryLookup {
    pub name: String,
    pub path: PathBuf,
    pub source: BinarySource,
}

/// Returns rustyKit's managed per-user sidecar bin directory:
/// - macOS: `~/Library/Application Support/dev.rustykit.desktop/bin`
/// - Windows: `%LOCALAPPDATA%\dev.rustykit.desktop\bin`
/// - Linux: `$XDG_DATA_HOME/rustykit/bin` or `~/.local/share/rustykit/bin`
pub fn managed_bin_dir() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        let home = std::env::var_os("HOME")?;
        return Some(
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("dev.rustykit.desktop")
                .join("bin"),
        );
    }
    if cfg!(windows) {
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            return Some(
                PathBuf::from(local_app_data)
                    .join("dev.rustykit.desktop")
                    .join("bin"),
            );
        }
        if let Some(app_data) = std::env::var_os("APPDATA") {
            return Some(
                PathBuf::from(app_data)
                    .join("dev.rustykit.desktop")
                    .join("bin"),
            );
        }
        return None;
    }
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        return Some(PathBuf::from(xdg).join("rustykit").join("bin"));
    }
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("rustykit")
            .join("bin"),
    )
}

fn bundled_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.to_path_buf());
            dirs.push(parent.join("bin"));
            // macOS .app bundle: Contents/MacOS/rustykit -> Contents/Resources/bin
            if let Some(contents) = parent.parent() {
                dirs.push(contents.join("Resources").join("bin"));
                dirs.push(contents.join("Resources"));
                dirs.push(contents.join("Frameworks"));
            }
        }
    }
    dirs
}

fn binary_filename(name: &str) -> String {
    if cfg!(windows) && !name.to_ascii_lowercase().ends_with(".exe") {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// Discovers an executable binary checking override env, bundled app sidecars,
/// managed user sidecar directory, and finally system paths.
pub fn locate_binary(name: &str) -> Option<BinaryLookup> {
    let bin_name = binary_filename(name);

    // 1. Explicit env override (`RUSTYKIT_BIN_DIR`)
    if let Some(override_dir) = std::env::var_os("RUSTYKIT_BIN_DIR") {
        let p = PathBuf::from(override_dir).join(&bin_name);
        if p.is_file() {
            return Some(BinaryLookup {
                name: name.to_string(),
                path: p,
                source: BinarySource::Override,
            });
        }
    }

    // 2. Bundled inside app package (sidecar / Resources / Frameworks)
    for dir in bundled_search_dirs() {
        let p = dir.join(&bin_name);
        if p.is_file() {
            return Some(BinaryLookup {
                name: name.to_string(),
                path: p,
                source: BinarySource::Bundled,
            });
        }
    }

    // 3. Managed per-user bin directory
    if let Some(managed) = managed_bin_dir() {
        let p = managed.join(&bin_name);
        if p.is_file() {
            return Some(BinaryLookup {
                name: name.to_string(),
                path: p,
                source: BinarySource::Managed,
            });
        }
    }

    // 4. System PATH & standard package manager locations
    let mut sys_candidates = Vec::new();
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            sys_candidates.push(dir.join(&bin_name));
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        sys_candidates.push(PathBuf::from(home).join(".local").join("bin").join(&bin_name));
    }
    if !cfg!(windows) {
        sys_candidates.push(PathBuf::from("/opt/homebrew/bin").join(&bin_name));
        sys_candidates.push(PathBuf::from("/usr/local/bin").join(&bin_name));
        sys_candidates.push(PathBuf::from("/usr/bin").join(&bin_name));
    }
    sys_candidates
        .into_iter()
        .find(|p| p.is_file())
        .map(|path| BinaryLookup {
            name: name.to_string(),
            path,
            source: BinarySource::System,
        })
}

/// Convenience helper returning just the resolved path.
pub fn find_binary(name: &str) -> Option<PathBuf> {
    locate_binary(name).map(|b| b.path)
}

/// Discovers a bundled/managed/system shared library (e.g., `pdfium` -> `libpdfium.dylib` / `pdfium.dll`).
pub fn locate_shared_library(base_name: &str) -> Option<BinaryLookup> {
    let lib_name = if cfg!(target_os = "macos") {
        format!("lib{base_name}.dylib")
    } else if cfg!(windows) {
        format!("{base_name}.dll")
    } else {
        format!("lib{base_name}.so")
    };

    if let Some(override_dir) = std::env::var_os("RUSTYKIT_BIN_DIR") {
        let p = PathBuf::from(override_dir).join(&lib_name);
        if p.is_file() {
            return Some(BinaryLookup {
                name: base_name.to_string(),
                path: p,
                source: BinarySource::Override,
            });
        }
    }

    for dir in bundled_search_dirs() {
        let p = dir.join(&lib_name);
        if p.is_file() {
            return Some(BinaryLookup {
                name: base_name.to_string(),
                path: p,
                source: BinarySource::Bundled,
            });
        }
    }

    if let Some(managed) = managed_bin_dir() {
        let p = managed.join(&lib_name);
        if p.is_file() {
            return Some(BinaryLookup {
                name: base_name.to_string(),
                path: p,
                source: BinarySource::Managed,
            });
        }
    }

    if !cfg!(windows) {
        for dir in ["/opt/homebrew/lib", "/usr/local/lib", "/usr/lib"] {
            let p = PathBuf::from(dir).join(&lib_name);
            if p.is_file() {
                return Some(BinaryLookup {
                    name: base_name.to_string(),
                    path: p,
                    source: BinarySource::System,
                });
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_dir_is_non_empty() {
        assert!(managed_bin_dir().is_some());
    }

    #[test]
    fn locate_binary_respects_env_override() {
        let dir = std::env::temp_dir().join(format!("rustykit-runtime-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fake_name = binary_filename("rk_fake_tool");
        let fake_path = dir.join(&fake_name);
        std::fs::write(&fake_path, b"stub").unwrap();

        std::env::set_var("RUSTYKIT_BIN_DIR", &dir);
        let found = locate_binary("rk_fake_tool").expect("override binary should be found");
        assert_eq!(found.source, BinarySource::Override);
        assert_eq!(found.path, fake_path);
        std::env::remove_var("RUSTYKIT_BIN_DIR");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
