use std::path::Path;

fn code(rel: &str) -> String {
    let s = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(rel)).expect("a source file");
    s.split("\n#[cfg(test)]").next().unwrap_or(&s).to_string()
}

#[test]
fn what_opened_cases_took_is_shown_and_never_taken_off_what_can_be_moved() {
    let (swap, shown) = (code("house/swap.rs"), code("house/shown/swap.rs"));
    let reads = |s: &str| s.matches("in_flight {").count() + s.matches(".in_flight)").count() + s.matches("v.in_flight").count();
    assert_eq!((reads(&swap), reads(&shown)), (0, 0), "victim: a seller with cases under way, whose All leaves on the key as much again as the contracts already hold, and whose key change is then refused");
    assert_eq!(swap.matches("wallet::kept_from(").count(), 1, "what stays is asked in one place");
    let wallet = code("house/wallet.rs");
    assert_eq!(wallet.matches("eravon_watch::kept::from_key(").count(), 1, "the place a key change asks too");
}
