//! The file types Windows can open with Icon Picker, registered for the user by the shared `fuzen-launch` engine. This module
//! says which they are; the engine owns the registry keys and what Windows answers about them.

use std::io;
use std::path::{Path, PathBuf};

use fuzen_launch::{
    AppAssociationsSpec, AssociationEntrySpec, AssociationKind, FileAssociationsStatus, ProgIdSpec,
    Registry, ShellAssociation, WindowsRegistry, apply_file_associations, file_associations_status,
    refresh_file_associations, unregister_file_associations,
};

use super::right_click_entry::CLASSES_KEY_VARIABLE;

/// What Windows takes for "the file's own icon", and how the engine writes an icon's path.
const OWN_ICON: &str = "%1";
const WRITTEN_OWN_ICON: &str = r#""%1",0"#;

/// The file types of one copy of the app.
pub struct FileTypes {
    registry: Box<dyn Registry>,
    spec: AppAssociationsSpec,
    program: PathBuf,
}

impl FileTypes {
    /// Those of the running app, called `app_name`.
    pub fn of_this_app(app_name: &str) -> io::Result<Self> {
        let test_key = std::env::var(CLASSES_KEY_VARIABLE).ok();
        let registry = UserRegistry {
            root: test_key.map(|key| format!(r"{key}\Files\")),
        };
        let program = std::env::current_exe()?;
        Ok(Self::new(Box::new(registry), app_name, &program))
    }

    pub fn new(registry: Box<dyn Registry>, app_name: &str, program: &Path) -> Self {
        let description = "Gives folders a custom icon, and builds icons.";
        let mut spec = AppAssociationsSpec::new(app_name, description);
        let name = app_name.replace(' ', "");
        let (icon, svg) = (format!("{name}.Icon"), format!("{name}.Svg"));
        spec.prog_ids = vec![
            ProgIdSpec {
                // Each .ico goes on showing itself.
                icon_path: Some(OWN_ICON.into()),
                ..ProgIdSpec::new(&icon, "Icon")
            },
            ProgIdSpec::new(&svg, "SVG Image"),
        ];
        spec.entries = vec![
            AssociationEntrySpec::file_ext(".ico", &icon),
            AssociationEntrySpec::file_ext(".svg", &svg),
        ];
        Self {
            registry,
            spec,
            program: program.to_path_buf(),
        }
    }

    /// What opens each type now, for Settings.
    pub fn status(&self, ticked: &[String]) -> FileAssociationsStatus {
        file_associations_status(
            self.registry.as_ref(),
            &self.spec,
            &self.program,
            Some(ticked),
            None,
            false,
        )
    }

    /// Has this copy open the ticked types, and gives the others back.
    pub fn apply(&self, ticked: &[String]) -> io::Result<()> {
        apply_file_associations(self.registry.as_ref(), &self.spec, &self.program, ticked)
    }

    /// Writes the ticked types again when this copy was moved or installed again. Another copy's stay as they are, and so does
    /// what another app opens.
    pub fn repair(&self, ticked: &[String]) -> io::Result<bool> {
        refresh_file_associations(
            self.registry.as_ref(),
            &self.spec,
            &self.program,
            Some(ticked),
            None,
            false,
        )
    }

    /// Takes away what this copy registered.
    pub fn turn_off_own(&self) -> io::Result<()> {
        unregister_file_associations(self.registry.as_ref(), &self.spec, &self.program)
    }
}

/// The user's registry, or a test's own part of it.
struct UserRegistry {
    /// What comes before every key in a test, so it never touches the file types of whoever runs it.
    root: Option<String>,
}

impl UserRegistry {
    fn key(&self, key: &str) -> String {
        format!("{}{key}", self.root.as_deref().unwrap_or_default())
    }

    fn is_test(&self) -> bool {
        self.root.is_some()
    }
}

impl Registry for UserRegistry {
    fn get(&self, key: &str, name: &str) -> Option<String> {
        let value = WindowsRegistry.get(&self.key(key), name)?;
        let is_own_icon = value == OWN_ICON && key.ends_with(r"\DefaultIcon");
        Some(if is_own_icon {
            WRITTEN_OWN_ICON.to_owned()
        } else {
            value
        })
    }

    fn get_hklm(&self, key: &str, name: &str) -> Option<String> {
        WindowsRegistry.get_hklm(key, name)
    }

    fn key_exists(&self, key: &str) -> bool {
        WindowsRegistry.key_exists(&self.key(key))
    }

    fn key_exists_hklm(&self, key: &str) -> bool {
        WindowsRegistry.key_exists_hklm(key)
    }

    fn resolve_association(&self, kind: AssociationKind, target: &str) -> ShellAssociation {
        if self.is_test() {
            ShellAssociation::FallbackToRegistry
        } else {
            WindowsRegistry.resolve_association(kind, target)
        }
    }

    fn is_empty(&self, key: &str) -> bool {
        WindowsRegistry.is_empty(&self.key(key))
    }

    fn subkeys(&self, key: &str) -> Vec<String> {
        WindowsRegistry.subkeys(&self.key(key))
    }

    fn value_names(&self, key: &str) -> Vec<String> {
        WindowsRegistry.value_names(&self.key(key))
    }

    fn set(&self, key: &str, name: &str, data: &str) -> io::Result<()> {
        let data = if data == WRITTEN_OWN_ICON {
            OWN_ICON
        } else {
            data
        };
        WindowsRegistry.set(&self.key(key), name, data)
    }

    fn remove_value(&self, key: &str, name: &str) -> io::Result<()> {
        WindowsRegistry.remove_value(&self.key(key), name)
    }

    fn remove_key(&self, key: &str) -> io::Result<()> {
        WindowsRegistry.remove_key(&self.key(key))
    }

    fn changed(&self) {
        if !self.is_test() {
            WindowsRegistry.changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use fuzen_launch::AssociationOwnerKind;

    use super::*;
    use crate::storage::new_id;

    const ICO_COMMAND: &str = r"Software\Classes\IconPicker.Icon\shell\open\command";

    /// A part of the registry of the test's own, deleted when it ends.
    struct TestRoot(String);

    impl TestRoot {
        fn new() -> Self {
            Self(format!(r"Software\Icon Picker Tests {}", new_id()))
        }

        fn registry(&self) -> UserRegistry {
            UserRegistry {
                root: Some(format!(r"{}\", self.0)),
            }
        }

        fn file_types(&self, app_name: &str, program: &Path) -> FileTypes {
            FileTypes::new(Box::new(self.registry()), app_name, program)
        }
    }

    impl Drop for TestRoot {
        fn drop(&mut self) {
            WindowsRegistry.remove_key(&self.0).unwrap();
        }
    }

    fn ticked(extensions: &[&str]) -> Vec<String> {
        extensions.iter().map(|&own| own.to_owned()).collect()
    }

    fn owner(types: &FileTypes, extension: &str, selected: &[String]) -> AssociationOwnerKind {
        let entries = types.status(selected).entries;
        let entry = entries.into_iter().find(|entry| entry.id == extension);
        entry.unwrap().owner_kind
    }

    #[test]
    fn ticked_types_open_with_this_copy_until_unticked() {
        let root = TestRoot::new();
        let program = std::env::current_exe().unwrap();
        let types = root.file_types("Icon Picker", &program);
        assert!(!types.status(&[]).registered);

        let both = ticked(&[".ico", ".svg"]);
        types.apply(&both).unwrap();

        let registry = root.registry();
        let command = registry.get(ICO_COMMAND, "").unwrap();
        assert_eq!(command, format!(r#""{}" "%1""#, program.display()));
        let own = AssociationOwnerKind::ThisAppDirect;
        assert_eq!(owner(&types, ".ico", &both), own);
        assert_eq!(owner(&types, ".svg", &both), own);

        let one = ticked(&[".svg"]);
        types.apply(&one).unwrap();
        assert_ne!(owner(&types, ".ico", &one), own);
        assert_eq!(owner(&types, ".svg", &one), own);

        types.turn_off_own().unwrap();
        assert!(!types.status(&one).registered);
        assert_eq!(registry.get(ICO_COMMAND, ""), None);
    }

    #[test]
    fn icon_files_go_on_showing_themselves() {
        let root = TestRoot::new();
        let types = root.file_types("Icon Picker", &std::env::current_exe().unwrap());
        let both = ticked(&[".ico", ".svg"]);
        types.apply(&both).unwrap();

        let key =
            |name: &str| format!(r"{}\Software\Classes\IconPicker.{name}\DefaultIcon", root.0);
        assert_eq!(WindowsRegistry.get(&key("Icon"), "").as_deref(), Some("%1"));
        assert!(
            WindowsRegistry
                .get(&key("Svg"), "")
                .unwrap()
                .ends_with(",0")
        );
        assert!(!types.repair(&both).unwrap(), "nothing is left to write");
    }

    #[test]
    fn moved_copy_is_repaired_and_another_one_left_alone() {
        let root = TestRoot::new();
        let program = std::env::current_exe().unwrap();
        let ico = ticked(&[".ico"]);
        let gone = Path::new(r"C:\Gone\IconPicker.exe");
        root.file_types("Icon Picker", gone).apply(&ico).unwrap();

        let types = root.file_types("Icon Picker", &program);
        assert!(types.repair(&ico).unwrap());
        let command = root.registry().get(ICO_COMMAND, "").unwrap();
        assert!(command.contains(&*program.to_string_lossy()), "{command}");

        let another = root.file_types("Icon Picker", gone);
        assert!(!another.repair(&ico).unwrap());
        another.turn_off_own().unwrap();
        assert_eq!(root.registry().get(ICO_COMMAND, ""), Some(command));
    }

    #[test]
    fn nothing_is_registered_until_a_type_is_ticked() {
        let root = TestRoot::new();
        let types = root.file_types("Icon Picker", &std::env::current_exe().unwrap());
        assert!(!types.repair(&[]).unwrap());
        assert!(!types.status(&[]).registered);
        // So there is something to delete.
        types.apply(&ticked(&[".ico"])).unwrap();
    }

    #[test]
    fn dev_version_has_types_of_its_own() {
        let root = TestRoot::new();
        let program = std::env::current_exe().unwrap();
        let (daily, dev) = (
            root.file_types("Icon Picker", &program),
            root.file_types("Icon Picker Dev", &program),
        );
        daily.apply(&ticked(&[".ico"])).unwrap();
        dev.apply(&ticked(&[".svg"])).unwrap();
        dev.turn_off_own().unwrap();
        assert!(daily.status(&ticked(&[".ico"])).registered);
        assert!(root.registry().get(ICO_COMMAND, "").is_some());
    }
}
