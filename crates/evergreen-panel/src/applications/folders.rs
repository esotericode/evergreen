// SPDX-License-Identifier: GPL-3.0-or-later
//! Search finds the folders of the home by name and opens them in the file
//! manager. Each one is started with the same checks as an application.
use super::{Application, Catalog, Opens};
use evergreen_settings::{desktop, folders::Folder};
use freedesktop_desktop_entry::get_languages_from_env;
use std::{path::PathBuf, sync::Arc};
use tokio::process::Child;

impl Application {
    pub(super) fn folders(
        paths: impl Iterator<Item = PathBuf>,
        by: &str,
        folders: Vec<Folder>,
    ) -> Vec<Self> {
        let Some(app) = desktop::installed(paths, Some(by), false).find(|app| app.id() == by)
        else {
            return vec![];
        };
        let languages = get_languages_from_env();
        let open = |folder: Folder| {
            let argv = app
                .entry
                .parse_exec_with_uris(&[folder.path.to_str()?], &languages)
                .ok()?;
            Some(Self {
                // Not a desktop ID, so it cannot be mistaken for one.
                id: format!("folder:{}", folder.usual),
                lowercase: folder.name.to_lowercase(),
                roles: vec![folder.usual.to_lowercase(), "folder".into()],
                keywords: vec![],
                suggested: None,
                generic_name: Some("Folder".into()),
                icon: Some(folder.icon.into()),
                window_class: None,
                terminal: false,
                inside: None,
                name: folder.name.clone(),
                full_name: None,
                file: Some(app.entry.path.clone()),
                program: app.program.clone(),
                args: argv.get(1..)?.to_vec(),
                directory: app.directory.clone(),
                opens: Opens::Nothing,
                folder: Some((folder, by.to_owned())),
            })
        };
        folders.into_iter().filter_map(open).collect()
    }
}

impl Catalog {
    /// An explicit default comes first, then the file manager on the taskbar,
    /// then any file manager. Without one there are no folders to offer.
    fn file_manager(&self, defaults: &[String]) -> Option<&Application> {
        let find = |id: &String, opens| {
            self.apps
                .iter()
                .find(|app| app.id == *id && app.opens >= opens)
        };
        defaults
            .iter()
            .find_map(|id| find(id, Opens::Files))
            .or_else(|| {
                self.quick_launch
                    .iter()
                    .find_map(|id| find(id, Opens::Folders))
            })
            .or_else(|| {
                self.apps
                    .iter()
                    .filter(|app| app.opens == Opens::Folders)
                    .min_by_key(|app| &app.id)
            })
            .map(AsRef::as_ref)
    }

    pub fn folder_opener(&self) -> Option<&str> {
        self.pages
            .iter()
            .find_map(|app| Some(app.folder.as_ref()?.1.as_str()))
    }

    /// Open a folder that is not one of the usual ones.
    pub fn open(&self, path: PathBuf) -> Option<impl Future<Output = Option<Child>> + use<>> {
        let by = self.folder_opener()?.to_owned();
        let deadline = super::now() + super::LAUNCH_TIMEOUT;
        Some(async move {
            let find = move || {
                let folder = Folder {
                    name: path.file_name()?.to_str()?.to_owned(),
                    usual: "",
                    icon: "folder",
                    path,
                };
                Application::folders(super::default_paths(), &by, vec![folder]).pop()
            };
            match tokio::task::spawn_blocking(find).await {
                Ok(Some(app)) => Arc::new(app).launch(deadline).await,
                _ => None,
            }
        })
    }

    pub(super) fn add_folders(
        &mut self,
        folders: Vec<Folder>,
        defaults: Vec<String>,
        paths: impl Iterator<Item = PathBuf>,
    ) {
        let Some(by) = self.file_manager(&defaults).map(|app| app.id.clone()) else {
            return;
        };
        let found = Application::folders(paths, &by, folders);
        self.pages.extend(found.into_iter().map(Arc::new));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::applications::{LAUNCH_TIMEOUT, now};
    use std::fs;

    #[test]
    fn folders_open_in_a_file_manager_and_are_checked_again() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("applications");
        let place = root.path().join("My \"notes\" $HOME");
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir(&place).unwrap();
        let app = |id: &str, exec: &str, category: &str| {
            let text = format!(
                "[Desktop Entry]\nType=Application\nName={id}\nCategories={category};\nMimeType=inode/directory;\nExec=/bin/true {exec}\n"
            );
            fs::write(dir.join(format!("{id}.desktop")), text).unwrap();
        };
        let paths = || std::iter::once(dir.clone());
        let folder = Folder {
            name: "Meine Dokumente".into(),
            usual: "Documents",
            icon: "folder-documents",
            path: place.clone(),
        };
        let read = |quick: &[&str], defaults: &[&str]| {
            let owned = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
            let mut catalog = Catalog::read(paths(), None);
            catalog.quick_launch = owned(quick);
            catalog.add_folders(vec![folder.clone()], owned(defaults), paths());
            catalog.pages.pop()
        };
        let by = |entry: &Option<Arc<Application>>| {
            entry.as_ref().unwrap().folder.as_ref().unwrap().1.clone()
        };

        // Accepting folders does not make a file manager.
        app("a-disk-usage", "%u", "Filesystem");
        app("b-no-argument", "", "FileManager");
        assert_eq!(read(&["a-disk-usage.desktop"], &[]), None);
        app("d-files", "--new %u", "FileManager");
        app("e-files", "%U", "FileManager");
        assert_eq!(
            by(&read(&[], &["b-no-argument.desktop"])),
            "d-files.desktop"
        );
        assert_eq!(by(&read(&["e-files.desktop"], &[])), "e-files.desktop");
        assert_eq!(
            by(&read(
                &["e-files.desktop"],
                &["gone.desktop", "a-disk-usage.desktop"]
            )),
            "a-disk-usage.desktop"
        );

        let entry = read(&[], &[]).unwrap();
        assert_eq!(entry.args, ["--new", place.to_str().unwrap()]);
        for query in ["meine dok", "documents", "folder"] {
            assert!(crate::launcher::finds(&entry, query), "{query}");
        }
        let start = |entry: &Application| entry.prepare(paths(), now() + LAUNCH_TIMEOUT).is_some();
        assert!(start(&entry));
        app("d-files", "--other %u", "FileManager");
        assert!(!start(&entry));
        app("d-files", "--new %u", "FileManager");
        assert!(start(&entry));
        fs::remove_dir(&place).unwrap();
        assert!(!start(&entry));
    }
}
