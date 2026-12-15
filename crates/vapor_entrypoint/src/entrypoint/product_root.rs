fn discover_product_root(executable: &Path) -> Option<PathBuf> {
    let executable = fs::canonicalize(executable).ok()?;
    let directory = executable.parent()?;
    if directory.file_name().is_some_and(|name| name == "bin") {
        return directory.parent().map(Path::to_path_buf);
    }
    if directory
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|name| name == "bin")
    {
        return directory
            .parent()
            .and_then(Path::parent)
            .map(Path::to_path_buf);
    }
    // The Steam Packagepack locator is shipped in the product root. Accept
    // that layout as well as the older bin/<target>/ launch-option location.
    Some(directory.to_path_buf())
}

fn discover_vapor_home() -> Option<PathBuf> {
    let root = vapor_product_layout::vapor_root();
    resolve_vapor_home(None, root.as_deref())
}

fn resolve_vapor_home(
    _ambient_vapor_home: Option<&Path>,
    selected_root: Option<&Path>,
) -> Option<PathBuf> {
    selected_root.and_then(selected_vapor_home_from_root)
}

fn selected_vapor_home_from_root(root: &Path) -> Option<PathBuf> {
    let products =
        vapor_product_layout::StandaloneProductLayout::from_vapor_root(root.to_path_buf());
    let active_version = products.active_version().ok()??;
    let release = products.release_root(&active_version).ok()?;
    let releases = products.releases_root();
    let apps = products.root().parent()?;
    for directory in [apps, products.root(), releases.as_path(), release.as_path()] {
        let metadata = fs::symlink_metadata(directory).ok()?;
        if is_link_or_reparse_point(&metadata) || !metadata.is_dir() {
            return None;
        }
    }
    let canonical_releases = releases.canonicalize().ok()?;
    let release = release
        .canonicalize()
        .ok()
        .filter(|release| release.starts_with(&canonical_releases))?;
    if !is_vapor_home(&release) {
        return None;
    }
    Some(release)
}

fn is_vapor_home(path: &Path) -> bool {
    let marker_path = path.join("Vapor-Home.toml");
    let Ok(marker_metadata) = fs::symlink_metadata(&marker_path) else {
        return false;
    };
    if is_link_or_reparse_point(&marker_metadata) || !marker_metadata.is_file() {
        return false;
    }
    let Ok(marker) = fs::read_to_string(marker_path) else {
        return false;
    };
    marker.lines().any(|line| line.trim() == "[home]")
        && marker.lines().any(|line| line.trim() == "schema = 1")
        && marker
            .lines()
            .any(|line| line.trim() == "product = \"ghf-studios/vapor\"")
}

fn is_link_or_reparse_point(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;

        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        return metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0;
    }
    #[cfg(not(windows))]
    false
}

fn runtime_bin_directory(vapor_home: &Path) -> PathBuf {
    vapor_home.join("bin").join(runtime_target())
}

fn runtime_target() -> &'static str {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "x86_64-pc-windows-gnullvm"
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        "x86_64-unknown-linux-gnu"
    }
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64")
    )))]
    {
        "unsupported-target"
    }
}

fn show_user_error(title: &str, message: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let title: Vec<u16> = std::ffi::OsStr::new(title)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let message: Vec<u16> = std::ffi::OsStr::new(message)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(
                window: *mut std::ffi::c_void,
                text: *const u16,
                caption: *const u16,
                kind: u32,
            ) -> i32;
        }
        // The entrypoint is a GUI-subsystem binary launched by Steam, so
        // stderr alone would leave the player with no actionable message.
        unsafe {
            MessageBoxW(std::ptr::null_mut(), message.as_ptr(), title.as_ptr(), 0x10);
        }
    }

    #[cfg(target_os = "linux")]
    {
        for (program, arguments) in [
            (
                "zenity",
                vec!["--error", "--title", title, "--text", message],
            ),
            ("kdialog", vec!["--title", title, "--error", message]),
        ] {
            if Command::new(program).args(arguments).status().is_ok() {
                return;
            }
        }
    }
}

fn platform_script(app_root: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        app_root.join("bin").join("vapor-launch.cmd")
    }
    #[cfg(not(windows))]
    {
        app_root.join("bin").join("vapor-launch.sh")
    }
}

fn vapor_root() -> Option<PathBuf> {
    vapor_product_layout::vapor_root()
}

#[cfg(windows)]
fn shell_safe_product_root(path: PathBuf) -> PathBuf {
    strip_windows_verbatim_prefix(&path)
}

#[cfg(not(windows))]
fn shell_safe_product_root(path: PathBuf) -> PathBuf {
    path
}

#[cfg(windows)]
fn strip_windows_verbatim_prefix(path: &Path) -> PathBuf {
    let path = path.as_os_str().to_string_lossy();
    if let Some(path) = path.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{path}"));
    }
    if let Some(path) = path.strip_prefix(r"\\?\") {
        return PathBuf::from(path);
    }
    PathBuf::from(path.as_ref())
}
