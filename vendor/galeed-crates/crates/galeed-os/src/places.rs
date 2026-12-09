use std::path::{Path, PathBuf};

pub const DIR: &str = ".galeed-desk.d";

pub const POINTER: &str = ".galeed-desk-pointer";

pub const CLI_LINK: &str = "galeed";

pub const APP_FOLDER: &str = "galeed-desk";

const MACHINE_FILE_DOT: &str = ".galeed-desk-machine";
const MACHINE_FILE_PLAIN: &str = "machine";

pub fn own_folder(root: &Path, layout: crate::Layout) -> PathBuf {
    match layout {
        crate::Layout::Itself => root.to_path_buf(),
        crate::Layout::AppFolder => root.join(APP_FOLDER),
    }
}

pub fn machine_file_in(root: &Path, layout: crate::Layout) -> PathBuf {
    match layout {
        crate::Layout::Itself => root.join(MACHINE_FILE_DOT),
        crate::Layout::AppFolder => own_folder(root, layout).join(MACHINE_FILE_PLAIN),
    }
}

pub fn dir_in(root: &Path, layout: crate::Layout) -> PathBuf {
    own_folder(root, layout).join(DIR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desks_own_places_are_two_and_distinct_under_either_layout() {
        let root = Path::new("/r");
        for layout in [crate::Layout::Itself, crate::Layout::AppFolder] {
            let (id, machine) = (machine_file_in(root, layout), dir_in(root, layout));
            assert!(id != machine, "{layout:?}");
            assert_eq!(machine.parent(), Some(own_folder(root, layout).as_path()), "{layout:?}");
            assert!(root.join(POINTER) != machine && root.join(POINTER) != id, "the pointer is no other place's name");
        }
                {
            assert_eq!(dir_in(root, crate::Layout::Itself), Path::new("/r/.galeed-desk.d"));
            assert_eq!(dir_in(root, crate::Layout::AppFolder), Path::new("/r/galeed-desk/.galeed-desk.d"));
        }
    }

    #[test]
    fn the_familys_default_is_this_desks_machine_directory() {
        let home = crate::scratch_dir("places");
        assert_eq!(crate::machine::of(&crate::machine::pointer_dir(&home)).expect("default").0, crate::app_data_dir(&home).join(DIR));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_pointer_that_does_not_read_is_said_and_never_skipped() {
        let home = crate::scratch_dir("pointer");
        let at = crate::app_data_dir(&home).join(POINTER);
        std::fs::create_dir_all(&at).expect("a directory under the pointer's name");
        assert!(matches!(crate::machine::of(&crate::machine::pointer_dir(&home)), Err(crate::machine::Unread::Pointer(..))), "a directory is not a pointer");
        std::fs::remove_dir(&at).expect("gone");
        std::fs::write(&at, b"").expect("empty");
        assert!(matches!(crate::machine::of(&crate::machine::pointer_dir(&home)), Err(crate::machine::Unread::PointerShape(..))), "an empty pointer");
        let there = home.join("elsewhere");
        std::fs::write(&at, format!("{}\n", there.display())).expect("pointer");
        assert_eq!(crate::machine::of(&crate::machine::pointer_dir(&home)).expect("pointer").0, there);
        let _ = std::fs::remove_dir_all(&home);
    }
}
