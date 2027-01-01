use eravon_dispute::evidence;
use eravon_evidence_case::sheet;

const ME: &str = "0xa1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
const INSTANCE: &str = "0xc2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2";
const LOGIC: &str = "0xeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";

#[test]
fn files_held_in_memory_give_the_manifest_the_same_files_on_disk_give() {
    let dir = std::env::temp_dir().join(format!("eravon-same-sheet-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let files: [(&str, &[u8]); 3] = [("photo.png", &[7; 900]), ("a chat.txt", b"it arrived torn"), ("empty.txt", b"")];
    for (n, b) in files {
        std::fs::write(dir.join(n), b).expect("written");
    }
    let case = format!("0x{:0>64}", "7");
    let (items, origins) = evidence::items("", None, None, dir.to_str()).expect("listed");
    let disk = evidence::sheet_for(items, origins, ME, INSTANCE, &case, 1, LOGIC, Some("torn".into())).expect("a manifest");
    let held = files.iter().map(|(n, b)| sheet::item(n, b).expect("listed")).collect();
    let page = sheet::written(sheet::in_order(held), ME, INSTANCE, &case, 1, LOGIC, Some("torn".into())).expect("a manifest");
    std::fs::remove_dir_all(&dir).expect("cleared");
    assert_eq!((&page.bytes, page.manifest, &page.files), (&disk.bytes, disk.manifest, &disk.files), "victim: a party whose web page lodges another hash than the judge finds over the same files");
    let id: [u8; 32] = std::array::from_fn(|i| if i == 31 { 7 } else { 0 });
    let call = sheet::lodging(INSTANCE, id, page.manifest).expect("the call");
    assert_eq!(call.to.to_ascii_lowercase(), INSTANCE);
    assert!(call.data.windows(32).any(|w| w == page.manifest) && call.data.windows(32).any(|w| w == id), "the case and the digest are what is lodged");
}
