use std::path::{Path, PathBuf};

const WHOLE: [&str; 4] = ["ledger::read(", "ledger::read_over(", "judge::whole(", ".judge(None"];

const AUDITS: [(&str, &str); 6] = [
    ("eravon-scan/src/ledger.rs", "the reader itself"),
    ("eravon-scan/src/bin/erx.rs", "erx ledger: the command line's audit verb"),
    ("eravon-recheck/src/judge.rs", "the dossier recheck audits the whole ledger by law"),
    ("eravon-cands/src/judge.rs", "the one whole read the audit queue and the command line's seal call"),
    ("eravon-cli/src/deskops/seal.rs", "the command line's seal: the person's own press, inline"),
    ("app/src/house/audits.rs", "the background audit queue: the Audit key"),
];

fn sources(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root).expect("crates").flatten().map(|e| e.path().join("src")).filter(|p| p.is_dir()).collect();
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    out
}

#[test]
fn no_releasing_read_calls_the_whole_ledger_read() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut seen: Vec<String> = Vec::new();
    for p in sources(&root) {
        let rel = p.strip_prefix(&root).map(|x| x.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        let text = std::fs::read_to_string(&p).unwrap_or_default();
        let live = text.split("\n#[cfg(test)]").next().unwrap_or(&text);
        for w in WHOLE {
            if live.contains(w) && !AUDITS.iter().any(|(f, _)| *f == rel) {
                seen.push(format!("{rel}: {w}"));
            }
        }
    }
    assert!(seen.is_empty(), "a releasing read reads the whole ledger: {seen:?}");
    for (f, _) in AUDITS {
        let text = std::fs::read_to_string(root.join(f)).expect("the audit's own file");
        assert!(WHOLE.iter().any(|w| text.contains(w)), "{f} is listed and reads the whole ledger");
    }
}

#[test]
fn the_audit_keys_call_reaches_the_queue_and_nothing_else_starts_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut starts: Vec<String> = Vec::new();
    for p in sources(&root) {
        let rel = p.strip_prefix(&root).map(|x| x.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        let text = std::fs::read_to_string(&p).unwrap_or_default();
        let live = text.split("\n#[cfg(test)]").next().unwrap_or(&text);
        if (live.contains("audits::start(") || live.contains("audits::ask(")) && rel != "app/src/house/audits.rs" {
            starts.push(rel);
        }
    }
    starts.sort();
    assert_eq!(starts, vec!["app/src/house/exec/cands.rs".to_string(), "app/src/house/judge_card.rs".to_string()], "the Audit key's step and the seal press, only");
}
