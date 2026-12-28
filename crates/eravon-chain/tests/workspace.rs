const SNAPSHOT: &str = "../vendor/zikaron-crates/crates";

fn sources(crates: &[&str]) -> Vec<std::path::PathBuf> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    let mut stack: Vec<std::path::PathBuf> = crates.iter().map(|c| root.join(c).join("src")).collect();
    while let Some(at) = stack.pop() {
        for e in std::fs::read_dir(&at).expect("a source folder").filter_map(Result::ok) {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                files.push(p);
            }
        }
    }
    files
}

fn reading() -> String {
    format!("{SNAPSHOT}/zikaron-anchor")
}

#[test]
fn every_read_of_logs_by_several_nodes_goes_through_the_one_entry() {
    const READERS: [&str; 8] = ["paged", "logs_judged_over", "held_among", "latest_among", "accessions_under", "read_notices", "run_picked", "run_knowing_picked"];
    const ASKS_AT_ONCE: [&str; 3] = ["until_enough(", "each_node(", "asked_until("];
    let files = sources(&["eravon-chain", "eravon-send", "app", &reading()]);
    let code = |text: &str| -> String { text.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n") };
    let mut defined = std::collections::BTreeSet::new();
    let mut red = Vec::new();
    for f in &files {
        let text = code(&std::fs::read_to_string(f).expect("a source file"));
        let here = f.ends_with("zikaron-anchor/src/action.rs");
        for word in ["cut_again(", "split_widths("] {
            if !here && text.contains(word) {
                red.push(format!("{}: {word}", f.display()));
            }
        }
        let mut bodies: Vec<(String, String)> = Vec::new();
        for line in text.lines() {
            let t = line.trim_start();
            let head = ["pub(crate) fn ", "pub(super) fn ", "pub fn ", "fn "].iter().find_map(|p| t.strip_prefix(p));
            match head {
                Some(rest) => {
                    let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                    defined.insert(name.clone());
                    bodies.push((name, String::new()));
                }
                None => {
                    if let Some((_, b)) = bodies.last_mut() {
                        b.push_str(line);
                        b.push('\n');
                    }
                }
            }
        }
        for (name, body) in bodies {
            let at_once = ASKS_AT_ONCE.iter().any(|w| body.contains(w));
            let reads = READERS.iter().any(|r| body.contains(&format!("{r}(")));
            if at_once && reads && !body.contains("cut_and_ask(") {
                red.push(format!("{}: {name}", f.display()));
            }
        }
    }
    for r in READERS {
        assert!(defined.contains(r), "a reader the pin names is no function: {r}");
    }
    assert!(red.is_empty(), "reads of logs by several nodes not through `cut_and_ask`: {red:?}");
}

fn holds_the_doors(file: &str) -> bool {
    file.rsplit(['/', '\\']).take(3).eq(["action.rs", "src", "zikaron-anchor"])
}

#[test]
fn the_file_of_the_two_doors_is_known_by_its_parts_whichever_way_a_system_writes_a_path() {
    for its in ["/w/crates/zikaron-anchor/../zikaron-anchor/src/action.rs", r"D:\w\crates\zikaron-anchor\..\zikaron-anchor\src\action.rs", r"\\?\D:\w\crates\zikaron-anchor/src\action.rs"] {
        assert!(holds_the_doors(its), "{its}; victim: a build on Windows, where the two doors are told as waits outside them");
    }
    for other in ["/w/crates/zikaron-send/src/action.rs", r"D:\w\crates\zikaron-anchor\src\scan\action.rs", r"D:\w\crates\not-zikaron-anchor\src\action.rs", "/w/crates/zikaron-anchor/src/transaction.rs", "action.rs"] {
        assert!(!holds_the_doors(other), "{other}; victim: a wait in another file that passes as a door");
    }
}

#[test]
fn every_wait_in_the_reading_and_sending_crates_goes_through_one_of_the_two_named_doors() {
    const DOORS: [&str; 2] = ["after_a_beat", "step_aside"];
    let files = sources(&["eravon-chain", "eravon-send", &reading()]);
    let mut tests: std::collections::BTreeSet<std::path::PathBuf> = std::collections::BTreeSet::new();
    let mut code: Vec<(std::path::PathBuf, String)> = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).expect("a source file");
        let lines: Vec<&str> = text.lines().collect();
        let stem = f.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let dir = f.parent().expect("a folder");
        let under = if stem == "lib" || stem == "mod" || stem == "main" || f.parent().is_some_and(|d| d.ends_with("bin")) { dir.to_path_buf() } else { dir.join(stem) };
        let mut kept = String::new();
        let mut i = 0;
        while i < lines.len() {
            if lines[i].trim_end() == "#[cfg(test)]" {
                let next = lines.get(i + 1).copied().unwrap_or("");
                if let Some(m) = next.strip_prefix("mod ").and_then(|r| r.trim_end().strip_suffix(';')) {
                    tests.insert(under.join(format!("{m}.rs")));
                    tests.insert(under.join(m).join("mod.rs"));
                    i += 2;
                    continue;
                }
                i += 1;
                let open = lines.get(i).is_some_and(|l| l.trim_end().ends_with('{'));
                while i < lines.len() {
                    let l = lines[i].trim_end();
                    i += 1;
                    if (open && l == "}") || (!open && l.ends_with(';')) {
                        break;
                    }
                }
                continue;
            }
            kept.push_str(lines[i].split("//").next().unwrap_or(""));
            kept.push('\n');
            i += 1;
        }
        code.push((f.clone(), kept));
    }
    let mut found: Vec<(String, String, usize)> = Vec::new();
    for (f, text) in code.iter().filter(|(f, _)| !tests.contains(f)) {
        let mut name = String::new();
        let mut here: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        for line in text.lines() {
            let t = line.trim_start();
            if let Some(rest) = ["pub(crate) fn ", "pub(super) fn ", "pub fn ", "fn "].iter().find_map(|p| t.strip_prefix(p)) {
                name = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            }
            let n = line.matches("sleep(").count();
            if n > 0 {
                *here.entry(name.clone()).or_default() += n;
            }
        }
        found.extend(here.into_iter().map(|(n, k)| (f.display().to_string(), n, k)));
    }
    assert!(tests.iter().any(|t| t.ends_with("scan/vouch_tests.rs")), "the test files are told apart: {tests:?}");
    let at_doors: Vec<&(String, String, usize)> = found.iter().filter(|(f, n, _)| holds_the_doors(f) && DOORS.contains(&n.as_str())).collect();
    let elsewhere: Vec<&(String, String, usize)> = found.iter().filter(|(f, n, _)| !(holds_the_doors(f) && DOORS.contains(&n.as_str()))).collect();
    assert!(elsewhere.is_empty(), "a wait outside the two doors; wait for the world through `after_a_beat`, make way through `step_aside`; victim: a wait that keeps a moving answer it should ask again, or drops one it should keep: {elsewhere:?}");
    assert_eq!(at_doors.iter().map(|(_, n, k)| (n.as_str(), *k)).collect::<std::collections::BTreeSet<_>>(), DOORS.iter().map(|d| (*d, 1)).collect(), "each door sleeps in one place");
}

#[test]
fn the_reading_crates_start_threads_in_one_place() {
    let mut found: Vec<(String, &str)> = Vec::new();
    for path in sources(&["eravon-chain", "eravon-send", &reading()]) {
        let krate = path.ancestors().find(|a| a.join("Cargo.toml").is_file()).and_then(|a| a.file_name()).and_then(|n| n.to_str()).unwrap_or_default().to_string();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
        if name == "tests.rs" || name.ends_with("_tests.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a source file");
        let shipped = text.split("#[cfg(test)]").next().unwrap_or_default();
        let code: String = shipped.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        for needle in ["thread::spawn", "thread::Builder", "thread::scope", "spawn_scoped"] {
            for _ in code.matches(needle) {
                found.push((format!("{krate}/{name}"), needle));
            }
        }
    }
    found.sort();
    let want: Vec<(String, &str)> = vec![
        ("zikaron-anchor/ahead.rs".to_string(), "spawn_scoped"),
        ("zikaron-anchor/ahead.rs".to_string(), "thread::Builder"),
        ("zikaron-anchor/ahead.rs".to_string(), "thread::scope"),
        ("zikaron-anchor/endpoints.rs".to_string(), "thread::Builder"),
    ];
    assert_eq!(found, want, "a thread started outside the one place");
}
