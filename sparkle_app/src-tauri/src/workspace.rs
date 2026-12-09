use std::{
    fs,
    io::{self, ErrorKind},
    path::{Component, Path, PathBuf},
};

/// Prefer a source checkout for development. Installed and portable builds
/// receive a documents-only directory inside the application profile.
pub fn select_workspace(
    app_data: &Path,
    current_dir: Option<&Path>,
    executable_dir: Option<&Path>,
) -> io::Result<PathBuf> {
    fs::create_dir_all(app_data)?;
    let app_data = app_data.canonicalize()?;

    for candidate in current_dir
        .into_iter()
        .chain(executable_dir)
        .flat_map(Path::ancestors)
    {
        if !candidate.join("adaptiveneuralnetwork").is_dir()
            || !candidate.join("sparkle_app/src-tauri/Cargo.toml").is_file()
        {
            continue;
        }
        let candidate = candidate.canonicalize()?;
        if !app_data.starts_with(&candidate) && !candidate.starts_with(&app_data) {
            return Ok(candidate);
        }
    }

    let workspace = app_data.join("workspace");
    match fs::create_dir(&workspace) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    if workspace.is_dir() && workspace.canonicalize()? == workspace {
        return Ok(workspace);
    }
    Err(io::Error::new(
        ErrorKind::PermissionDenied,
        "Katalog dokumentów workspace został przekierowany.",
    ))
}

/// The root is canonicalized at startup and cannot change during the session.
/// A new file is allowed when its nearest existing ancestor is inside the root.
pub fn resolve_workspace_relative_path(
    workspace: &Path,
    relative_path: &str,
) -> Result<PathBuf, String> {
    resolve_workspace_paths(workspace, relative_path).map(|(path, _)| path)
}

pub fn resolve_workspace_paths(
    workspace: &Path,
    relative_path: &str,
) -> Result<(PathBuf, PathBuf), String> {
    let relative = Path::new(relative_path);
    if relative.has_root()
        || relative.components().any(|component| {
            matches!(
                component,
                Component::Prefix(_) | Component::RootDir | Component::ParentDir
            )
        })
    {
        return Err("Dozwolone są wyłącznie ścieżki względne do katalogu roboczego.".into());
    }

    if !workspace.is_dir() || !workspace.canonicalize().is_ok_and(|root| root == workspace) {
        return Err("Katalog roboczy jest niedostępny lub został przekierowany.".into());
    }

    let target = workspace.join(relative);
    let resolved = resolve_existing_ancestor(&target)?;
    if resolved.starts_with(workspace) {
        return Ok((target, resolved));
    }
    Err("Ścieżka wykracza poza dozwolony katalog roboczy.".into())
}

pub fn resolve_existing_ancestor(path: &Path) -> Result<PathBuf, String> {
    for ancestor in path.ancestors() {
        match ancestor.symlink_metadata() {
            Ok(_) => {
                let canonical = ancestor
                    .canonicalize()
                    .map_err(|error| format!("Nie można rozwiązać ścieżki: {error}"))?;
                let suffix = path
                    .strip_prefix(ancestor)
                    .map_err(|error| format!("Nie można ustalić ścieżki docelowej: {error}"))?;
                return if suffix.as_os_str().is_empty() {
                    Ok(canonical)
                } else {
                    Ok(canonical.join(suffix))
                };
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Nie można sprawdzić ścieżki: {error}")),
        }
    }
    Err("Nie można ustalić istniejącego katalogu nadrzędnego.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
            let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "lightning-workspace-{}-{timestamp}-{sequence}",
                std::process::id()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn installed_workspace_keeps_legacy_profile_files_outside_the_editor() {
        let root = TempDir::new();
        let profile = root.0.join("profile");
        let install_dir = root.0.join("installed");
        fs::create_dir_all(install_dir.join("model")).unwrap();

        let workspace = select_workspace(&profile, None, Some(&install_dir)).unwrap();
        assert_eq!(workspace, profile.canonicalize().unwrap().join("workspace"));

        fs::create_dir(profile.join("db")).unwrap();
        fs::create_dir(profile.join("identity_vault")).unwrap();
        fs::write(profile.join("db/chat-autosave.jsonl"), "old history").unwrap();
        fs::write(profile.join("identity_vault/local.enc"), "old vault").unwrap();
        fs::write(profile.join("mock_weights.bin"), "old weights").unwrap();
        fs::write(profile.join("old-notes.md"), "old notes").unwrap();

        let updated_workspace = select_workspace(&profile, Some(&profile), None).unwrap();
        assert_eq!(updated_workspace, workspace);
        for private_file in [
            "db/chat-autosave.jsonl",
            "identity_vault/local.enc",
            "mock_weights.bin",
        ] {
            let resolved = resolve_workspace_relative_path(&workspace, private_file).unwrap();
            assert!(!resolved.exists());
            assert!(
                resolve_workspace_relative_path(&workspace, &format!("../{private_file}")).is_err()
            );
            assert!(profile.join(private_file).is_file());
        }
        assert_eq!(
            fs::read_to_string(profile.join("old-notes.md")).unwrap(),
            "old notes"
        );

        fs::create_dir(workspace.join("notes")).unwrap();
        let note = resolve_workspace_relative_path(&workspace, "notes/poznan.md").unwrap();
        fs::write(&note, "Poznań").unwrap();
        assert_eq!(fs::read_to_string(note).unwrap(), "Poznań");
    }

    #[test]
    fn development_workspace_uses_only_a_checkout_outside_the_profile() {
        let root = TempDir::new();
        let checkout = root.0.join("checkout");
        let tauri_dir = checkout.join("sparkle_app/src-tauri");
        fs::create_dir_all(&tauri_dir).unwrap();
        fs::create_dir(checkout.join("adaptiveneuralnetwork")).unwrap();
        fs::write(tauri_dir.join("Cargo.toml"), "").unwrap();

        let separate_profile = root.0.join("profile");
        let workspace = select_workspace(&separate_profile, Some(&tauri_dir), None).unwrap();
        assert_eq!(workspace, checkout.canonicalize().unwrap());

        let nested_profile = checkout.join("profile");
        let workspace = select_workspace(&nested_profile, Some(&tauri_dir), None).unwrap();
        assert_eq!(
            workspace,
            nested_profile.canonicalize().unwrap().join("workspace")
        );
    }

    #[cfg(unix)]
    #[test]
    fn workspace_rejects_redirection_to_private_storage() {
        use std::os::unix::fs::symlink;

        let root = TempDir::new();
        let profile = root.0.join("profile");
        let workspace = select_workspace(&profile, None, None).unwrap();
        let private = profile.join("db");
        fs::create_dir(&private).unwrap();
        symlink(&private, workspace.join("redirected")).unwrap();
        assert!(resolve_workspace_relative_path(&workspace, "redirected/new.txt").is_err());
        symlink(
            private.join("log"),
            workspace.join("sparkle_app_activity.log"),
        )
        .unwrap();
        assert!(resolve_workspace_relative_path(&workspace, "sparkle_app_activity.log").is_err());

        fs::rename(&workspace, profile.join("old-workspace")).unwrap();
        symlink(&private, &workspace).unwrap();
        assert!(select_workspace(&profile, None, None).is_err());
        assert!(resolve_workspace_relative_path(&workspace, "new.txt").is_err());
    }
}
