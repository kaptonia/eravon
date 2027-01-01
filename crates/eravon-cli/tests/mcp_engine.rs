use eravon::json::Value;
use eravon_cli::mcp::{self, Table};
use eravon_cli::verbs;

fn told(tool: &str) -> &'static str {
    if tool == "seller-note-handle" { "one" } else { "other" }
}

const KEPT: [&str; 3] = ["seller-note-handle", "seller-order-label", "seller-export"];

fn table() -> Table {
    let not_writes: Vec<&'static str> = verbs::HOME.iter().map(|(v, _)| *v).chain(verbs::VERBS.iter().copied()).filter(|v| !KEPT.contains(v) && !["seller-terms-hash", "seller-zikaron-status"].contains(v)).collect();
    Table {
        name: "engine-test",
        withheld: Box::leak(not_writes.into_boxed_slice()),
        reads: &[("seller-terms-hash", &["passcode"]), ("seller-zikaron-status", &["machine"]), ("seller-export", &["passcode"])],
        writes_too: &["seller-export"],
        home_optional: &[],
        as_home: &[("seller-zikaron-status", "home")],
        paths: &[("", "desktop")],
        joined: &[],
        sends: &["seller-note-handle"],
        alone_home: ("data", ""),
        alone_more: &[],
        door_reads: &[],
        told,
        says,
        guide: || "",
    }
}

fn says(tool: &str, param: &str) -> Option<(verbs::Takes, &'static str, &'static str)> {
    use verbs::Takes;
    match param {
        "now" if tool == "seller-order-label" => Some((Takes::Moment { by_clock: true }, "此刻", "the present")),
        "chain" => Some((Takes::Whole, "哪条链", "which chain")),
        "role" => Some((Takes::Words(&["party", "judge"]), "谁", "whom")),
        "address" => Some((Takes::Address, "谁", "who")),
        _ => None,
    }
}

fn tool<'a>(list: &'a Value, name: &str) -> &'a Value {
    let Some(Value::Arr(all)) = list.member("tools") else { panic!("tools") };
    all.iter().find(|t| t.member("name").and_then(Value::as_str) == Some(name)).unwrap_or_else(|| panic!("{name} listed"))
}

fn params(t: &Value) -> Vec<String> {
    match t.member("inputSchema").and_then(|s| s.member("properties")) {
        Some(Value::Obj(ms)) => ms.iter().map(|(k, _)| k.clone()).collect(),
        _ => panic!("properties"),
    }
}

fn required(t: &Value) -> bool {
    t.member("inputSchema").and_then(|s| s.member("required")).is_some()
}

fn required_names(t: &Value) -> Vec<String> {
    match t.member("inputSchema").and_then(|s| s.member("required")) {
        Some(Value::Arr(a)) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    }
}

fn hint(t: &Value, k: &str) -> Option<bool> {
    match t.member("annotations").and_then(|a| a.member(k)) {
        Some(Value::Bool(b)) => Some(*b),
        _ => None,
    }
}

#[test]
fn the_tools_are_read_off_the_verb_table_and_the_table_handed_in() {
    let t = table();
    let list = mcp::listed(&t);
    let Some(Value::Arr(all)) = list.member("tools") else { panic!("tools") };
    let names: Vec<&str> = all.iter().filter_map(|t| t.member("name").and_then(Value::as_str)).collect();
    assert_eq!(names, ["seller-note-handle", "seller-order-label", "seller-terms-hash", "seller-zikaron-status", "seller-export"]);

    let handle = tool(&list, "seller-note-handle");
    assert_eq!(params(handle), ["desktop", "now", "writer", "endpoint", "log-index", "table", "roots", "proxy", "chain", "logic", "address", "reminder"]);
    assert_eq!(required_names(handle), ["desktop", "now"], "victim: an agent that calls as the tool says and is refused every time for a now it was never told of");
    assert_eq!((hint(handle, "readOnlyHint"), hint(handle, "destructiveHint"), hint(handle, "openWorldHint")), (Some(false), Some(true), Some(true)));
    assert_eq!(handle.member("description").and_then(Value::as_str), Some("one"));

    let label = tool(&list, "seller-order-label");
    assert_eq!(hint(label, "destructiveHint"), None, "only the table's senders send");
    let endpoint = label.member("inputSchema").and_then(|s| s.member("properties")).and_then(|p| p.member("endpoint"));
    assert_eq!(endpoint.and_then(|e| e.member("type")).and_then(Value::as_str), Some("array"), "a repeated flag is a list");

    let hash = tool(&list, "seller-terms-hash");
    assert_eq!(params(hash), ["data", "now", "writer", "endpoint", "log-index", "table", "roots", "proxy", "chain", "logic", "file"], "a withheld flag is no parameter");
    assert_eq!(hint(hash, "readOnlyHint"), Some(true));
    assert_eq!(required_names(hash), ["data", "now"]);

    let status = tool(&list, "seller-zikaron-status");
    assert!(params(status).contains(&"desktop".to_string()) && !params(status).contains(&"home".to_string()), "the flag given as the home is named home");
    assert!(!params(status).contains(&"machine".to_string()));

    let export = tool(&list, "seller-export");
    assert_eq!(hint(export, "readOnlyHint"), Some(false), "a read tool that writes");
    assert!(required(export), "its home is required unless the table lets it be left out");
    assert!(!params(export).iter().any(|p| p == "passcode"));
}

#[test]
fn a_refused_token_is_named_where_it_stands() {
    assert_eq!(mcp::fault_at(br#"{"params":{"arguments":{"n":-1}}}"#), "params.arguments.n");
    assert_eq!(mcp::fault_at(br#"{"a":[1,2,3.5]}"#), "a.2");
    assert_eq!(mcp::fault_at(br#"{"a":9007199254740992}"#), "a");
    assert_eq!(mcp::fault_at(br#"{"a":9007199254740991,"b":1,"b":2}"#), "b");
    assert_eq!(mcp::fault_at(br#"{"a":01}"#), "a");
    let deep = format!("{}{}", "[".repeat(129), "]".repeat(129));
    assert_eq!(mcp::fault_at(deep.as_bytes()), (0..128).map(|_| "0").collect::<Vec<_>>().join("."));
    assert_eq!(mcp::fault_at(br#"{"a":"-1.5e3","b":[0,7]}"#), ".");
}

#[test]
fn a_row_of_the_desktops_verbs_can_be_offered_as_a_read_through_the_desktop() {
    let reads = Table { name: "engine-door-reads", door_reads: &["seller-order-label"], ..table() };
    let list = mcp::listed(&reads);
    let label = tool(&list, "seller-order-label");
    assert_eq!(hint(label, "readOnlyHint"), Some(true), "offered as a read");
    assert_eq!(required_names(label).first().map(String::as_str), Some("desktop"), "its home still required");
    let home = std::env::temp_dir().join("h");
    let given = vec![("desktop".to_string(), Value::Str(home.display().to_string()))];
    let through = mcp::argv_of(&reads, "seller-order-label", &given, false).expect("a tool").expect("an argv");
    assert_eq!(&through[..3], ["seller-order-label", "--desktop", &home.display().to_string()], "through the desktop, as a write goes");
    let alone = mcp::argv_of(&reads, "seller-order-label", &given, true).expect("a tool").expect("an argv");
    assert_eq!(&alone[..3], ["seller-order-label", "--data", &home.display().to_string()], "with the credential, as a write goes");
    assert_eq!(hint(tool(&mcp::listed(&table()), "seller-order-label"), "readOnlyHint"), Some(false), "none named: it writes");
}

#[test]
fn a_parameters_type_and_words_come_from_the_flags_kind() {
    let t = table();
    let list = mcp::listed(&t);
    let schema = |name: &str, param: &str| tool(&list, name).member("inputSchema").and_then(|s| s.member("properties")).and_then(|p| p.member(param)).cloned().unwrap_or_else(|| panic!("{name} {param}"));
    let word = |v: &Value, k: &str| v.member(k).and_then(Value::as_str).map(str::to_string);
    assert_eq!(word(&schema("seller-note-handle", "chain"), "type").as_deref(), Some("integer"), "victim: an AI that sends a chain's name where a whole number is read");
    assert_eq!(schema("seller-order-label", "role").member("enum"), Some(&Value::Arr(vec![Value::Str("party".into()), Value::Str("judge".into())])), "victim: an AI that guesses a word");
    assert!(word(&schema("seller-note-handle", "address"), "description").is_some_and(|d| d.contains("40")), "an address says its form");
    assert_eq!(schema("seller-note-handle", "writer"), Value::Obj(vec![("type".to_string(), Value::Str("string".into()))]), "a flag the table says nothing of stays a text");
    let at = std::env::temp_dir().join("h").display().to_string();
    let argv = |v: Value| mcp::argv_of(&t, "seller-note-handle", &[("desktop".to_string(), Value::Str(at.clone())), ("now".to_string(), Value::Str("5".into())), ("chain".to_string(), v)], false).expect("a tool");
    let by_number = argv(Value::Int(7)).expect("a whole number is taken as one");
    assert_eq!(by_number, argv(Value::Str("7".into())).expect("and as its digits"));
    assert!(by_number.windows(2).any(|w| w == ["--chain", "7"]), "{by_number:?}");
}

#[test]
fn what_an_entry_itself_must_have_is_required_beside_the_home() {
    let list = mcp::listed(&eravon_cli::mcptools::TABLE);
    assert_eq!(required_names(tool(&list, "seller-refund")), ["desktop", "instance"], "victim: an AI told of one missing flag a call");
    assert_eq!(required_names(tool(&list, "seller-settle-offer")), ["desktop", "buyer-bps", "expiry", "instance"]);
}

#[test]
fn no_group_of_flags_is_listed_twice() {
    let list = mcp::listed(&eravon_cli::mcptools::TABLE);
    let Some(Value::Arr(all)) = list.member("tools") else { panic!("tools") };
    for t in all {
        let schema = t.member("inputSchema").expect("a schema");
        let mut said: Vec<Value> = ["oneOf", "anyOf"].iter().filter_map(|k| schema.member(k).map(|v| Value::Obj(vec![(k.to_string(), v.clone())]))).collect();
        if let Some(Value::Arr(more)) = schema.member("allOf") {
            said.extend(more.iter().cloned());
        }
        assert!(said.iter().enumerate().all(|(i, g)| !said[..i].contains(g)), "victim: an AI told the same choice twice: {:?}: {said:?}", t.member("name"));
    }
}

#[test]
fn a_moment_left_out_is_the_machines_clock_where_the_host_says_so_and_one_given_is_taken_whatever_it_is() {
    let t = table();
    let clock = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("after 1970").as_secs();
    let at = std::env::temp_dir().join("g").display().to_string();
    let argv = |now: Option<Value>| {
        let mut given = vec![("desktop".to_string(), Value::Str(at.clone()))];
        given.extend(now.map(|v| ("now".to_string(), v)));
        mcp::argv_of(&t, "seller-order-label", &given, false).expect("a tool")
    };
    let moment = |argv: &[String]| argv.iter().position(|x| x == "--now").map(|i| argv[i + 1].parse::<u64>().expect("a whole number"));
    let before = clock();
    let filled = moment(&argv(None).expect("goes")).expect("victim: a buyer's AI that has no clock and made a moment up");
    assert!((before..=clock()).contains(&filled), "{filled}");
    for given in [5, before + 1_000_000] {
        assert_eq!(moment(&argv(Some(Value::Int(given))).expect("taken")), Some(given), "what the caller gives is used as given");
    }
    let list = mcp::listed(&t);
    assert_eq!(required_names(tool(&list, "seller-order-label")), ["desktop"], "what is filled in is not required");
}
