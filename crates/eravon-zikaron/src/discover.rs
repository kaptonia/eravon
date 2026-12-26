use eravon_store::atomic;

use crate::fault::{Absent, R};
use crate::index::{self, Stand};
use crate::seam;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    Manual,
    Pointer,
    Default,
}

impl Layer {
    pub fn name(self) -> &'static str {
        match self {
            Layer::Manual => seam::L_MANUAL,
            Layer::Pointer => seam::L_POINTER,
            Layer::Default => seam::L_DEFAULT,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub at: String,
    pub layer: Layer,
}

fn manual_layer(manual: Option<&str>) -> Option<&str> {
    manual.map(str::trim).filter(|s| !s.is_empty())
}


const POINTER_FALLS_BACK: bool = false;


fn stands(machine: &str) -> R<Stand> {
    index::stands(machine)
}

pub fn read_pointer(bytes: &[u8], folder: &std::path::Path) -> Option<String> {
    let s = std::str::from_utf8(bytes).ok()?;
    let line = s.strip_suffix('\n')?;
    if line.is_empty() || line.contains('\n') || line.contains('\r') {
        return None;
    }
    let p = std::path::Path::new(line);
    if p.is_absolute() {
        return Some(line.to_string());
    }
    let plain = p.components().all(|c| matches!(c, std::path::Component::Normal(_)));
    plain.then(|| folder.join(p).to_string_lossy().into_owned())
}

fn pointer_target(folder: &str) -> R<Option<(String, Result<String, String>)>> {
    let p = seam::pointer_path(folder);
    let bytes = match atomic::read_file(&p) {
        Ok(b) => b,
        Err(eravon_store::fault::Fault::Missing(_)) => return Ok(None),
        Err(e) => return Err(index::unreadable(&p, &e)),
    };
    let folder = std::path::Path::new(&p).parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    Ok(Some((p, read_pointer(&bytes, &folder).ok_or_else(|| String::from_utf8_lossy(&bytes).trim().chars().take(200).collect()))))
}

pub fn discover(home: &str, manual: Option<&str>) -> R<Link> {
    let mut looked: Vec<(String, String)> = Vec::new();

    if let Some(m) = manual_layer(manual) {
        match stands(m)? {
            Stand::Yes => return Ok(Link { at: m.to_string(), layer: Layer::Manual }),
            Stand::No(why) => looked.push((m.to_string(), why)),
        }
    }

    let folder = match seam::data_folder(home) {
        Ok(f) => f,
        Err(typed) => {
            looked.push((typed, format!("{} 该是一个绝对路径", eravon_literals::literals::ZIKARON_DATA_ENV)));
            return Err(Absent::NotConnected { looked }.into());
        }
    };

    if let Some((pointer, read)) = pointer_target(&folder)? {
        let (at, stand) = match read {
            Ok(at) => {
                let s = stands(&at)?;
                (at, s)
            }
            Err(held) => (held, Stand::No("指针档该恰是一行路径(绝对路径,或只含普通名的相对路径)加恰一个换行".to_string())),
        };
        match stand {
            Stand::Yes => return Ok(Link { at, layer: Layer::Pointer }),
            Stand::No(why) => {
                if !POINTER_FALLS_BACK {
                    return Err(Absent::PointerStale { pointer, at, why }.into());
                }
                looked.push((at, why));
            }
        }
    }

    let d = seam::default_dir(&folder);
    match stands(&d)? {
        Stand::Yes => Ok(Link { at: d, layer: Layer::Default }),
        Stand::No(why) => {
            looked.push((d, why));
            Err(Absent::NotConnected { looked }.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> String {
        let d = std::env::temp_dir().join(format!("eravon-zikaron-discover-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("scratch");
        d.to_string_lossy().into_owned()
    }

    fn standing(at: &str) {
        let p = seam::index_path(at);
        std::fs::create_dir_all(std::path::Path::new(&p).parent().expect("kits")).expect("kits dir");
        std::fs::write(&p, format!("{{\"{}\":\"{}\",\"{}\":[]}}", seam::F_FORM, seam::form(), seam::F_KITS)).expect("index");
    }

    fn base(home: &str) -> String {
        let b = seam::folder_from(home, None).expect("the folder ZIKARON keeps for this home");
        std::fs::create_dir_all(&b).expect("base");
        b
    }

    #[test]
    fn a_folder_an_older_zikaron_left_is_not_read_whether_it_stands_or_is_broken() {
        let home = scratch("older");
        let now = seam::default_dir(&base(&home));
        standing(&now);
        let older = ["Library", "Application Support", "ZIKARON"].iter().fold(std::path::PathBuf::from(&home), |p, s| p.join(s)).to_string_lossy().into_owned();
        standing(&older);
        let link = Link { at: now, layer: Layer::Default };
        assert_eq!(discover(&home, None).expect("the one in use"), link, "victim: a user shown the packages of a ZIKARON long since updated");
        std::fs::write(seam::index_path(&older), "x").expect("broken");
        assert_eq!(discover(&home, None).expect("the one in use"), link, "victim: a user whose packages are all out of reach because an old file is broken");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_folder_is_the_one_zikaron_itself_keeps() {
        let home = scratch("folder");
        let there = std::path::Path::new(&home).join("named").to_string_lossy().into_owned();
        assert_eq!(seam::folder_from(&home, Some(there.clone().into())), Ok(there), "victim: a user who set ZIKARON_DATA, told ZIKARON is not connected");
        assert_eq!(seam::folder_from(&home, Some("named".into())), Err("named".to_string()), "ZIKARON takes no relative folder either");
        let own = seam::folder_from(&home, None);
        assert_eq!(seam::folder_from(&home, Some(Default::default())), own, "set to nothing is not set");
        let want = if cfg!(windows) { ["AppData", "Local", "ZIKARON"].iter().fold(std::path::PathBuf::from(&home), |p, s| p.join(s)) } else { std::path::PathBuf::from(&home) };
        assert_eq!(own, Ok(want.to_string_lossy().into_owned()), "victim: a Windows user, told ZIKARON is not connected");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_pointer_of_any_other_shape_is_stale_never_a_fallback() {
        let home = scratch("shape");
        let folder = base(&home);
        standing(&seam::default_dir(&folder));
        let there = format!("{home}/elsewhere");
        standing(&there);
        for bad in [String::new(), "relative\n".into(), there.clone(), format!("{there}\n\n"), format!("{there}\r\n"), format!(" {there}\n"), format!("{there}\n{there}\n")] {
            std::fs::write(seam::pointer_path(&folder), &bad).expect("pointer");
            let e = discover(&home, None).expect_err(&format!("{bad:?}"));
            let named = if cfg!(windows) && bad.starts_with(' ') { "E_ZK_IO" } else { "E_ZK_POINTER_STALE" };
            assert_eq!(e.name(), named, "{bad:?}");
        }
        std::fs::write(seam::pointer_path(&folder), b"\xff\n").expect("pointer");
        assert_eq!(discover(&home, None).expect_err("not utf-8").name(), "E_ZK_POINTER_STALE");
        let _ = std::fs::remove_dir_all(&home);
    }
}
