use eravon_cli::mcptools::TABLE as T;
use eravon_cli::{deskwire, schema, verbs, verbwire};

fn row(verb: &str, homed: bool) -> Vec<&'static str> {
    verbs::accepts(verb, homed).unwrap_or_else(|| panic!("{verb} is a verb"))
}

fn homed(verb: &str) -> bool {
    verbs::HOME.iter().any(|(v, _)| *v == verb)
}

fn read(verb: &str) -> bool {
    T.reads.iter().any(|(r, _)| *r == verb)
}

fn tools() -> Vec<(&'static str, Vec<&'static str>)> {
    use eravon::json::Value;
    let list = eravon_cli::mcp::listed(&T);
    let listed = list.member("tools").and_then(Value::as_arr).expect("tools");
    listed
        .iter()
        .map(|tool| {
            let name = tool.member("name").and_then(Value::as_str).expect("a name");
            let verb = verbs::VERBS.iter().copied().find(|v| *v == name).unwrap_or_else(|| panic!("{name} is a verb"));
            let params: Vec<&'static str> = match tool.member("inputSchema").and_then(|s| s.member("properties")) {
                Some(Value::Obj(props)) => props.iter().map(|(p, _)| verbs::all_flag_names().into_iter().chain([verbs::HOME_FLAG]).find(|f| f == p).unwrap_or_else(|| panic!("{name} --{p} is a flag"))).collect(),
                _ => Vec::new(),
            };
            (verb, params)
        })
        .collect()
}

const AT_RELEASE: [&str; 269] = [
    "seller-vault-derive",
    "seller-vault-accounts",
    "seller-payout-show",
    "seller-terms-build",
    "seller-history",
    "seller-offer-sign",
    "seller-receipt-paste",
    "seller-watch",
    "seller-deploy",
    "seller-expire",
    "seller-claim",
    "seller-refund",
    "seller-settle-offer",
    "seller-settle",
    "seller-confirm-bysig",
    "seller-commit",
    "seller-sweep",
    "seller-dossier-export",
    "seller-statement-export",
    "seller-advance",
    "seller-redraw",
    "seller-zikaron-status",
    "seller-zikaron-kits",
    "seller-product-new",
    "seller-product-edit",
    "seller-product-save",
    "seller-product-import",
    "seller-product-publish",
    "seller-product-list",
    "seller-product-show",
    "seller-product-autodeliver",
    "seller-product-left",
    "seller-product-live",
    "seller-product-link",
    "seller-product-qr",
    "seller-product-resign",
    "seller-candidate-add",
    "seller-candidate-list",
    "seller-candidate-show",
    "seller-complaint-open",
    "seller-address-prove",
    "seller-login-sign",
    "seller-consent-send",
    "seller-complaint-write",
    "seller-candidate-remove",
    "seller-order-list",
    "seller-order-show",
    "seller-seat-set",
    "seller-settings-endpoints",
    "seller-chain-list",
    "seller-chain-check",
    "seller-chain-add",
    "seller-chain-remove",
    "seller-chain-home",
    "seller-settings-rest-add",
    "seller-settings-rest-remove",
    "seller-settings-log-index-add",
    "seller-settings-log-index-remove",
    "seller-settings-rest-mode",
    "seller-settings-log-asks",
    "seller-face-consent",
    "seller-home-measure",
    "seller-home-change",
    "seller-home-move",
    "seller-self-check",
    "seller-note-list",
    "seller-wallet-flows",
    "seller-wallet-bridge",
    "seller-wallet-bridge-next",
    "seller-wallet-quote",
    "seller-wallet-swap",
    "seller-wallet-wrap",
    "seller-wallet-unwrap",
    "seller-wallet-allowance-revoke",
    "seller-wallet-swap-cancel",
    "seller-book-list",
    "seller-book-add",
    "seller-book-rename",
    "seller-book-readdress",
    "seller-book-remove",
    "seller-message-lines",
    "seller-message-list",
    "seller-message-inbox",
    "seller-message-status",
    "seller-message-read",
    "seller-message-send",
    "seller-message-send-file",
    "seller-message-resend",
    "seller-message-fetch",
    "seller-message-mute",
    "seller-message-receiving",
    "seller-message-evidence",
    "seller-settings-messages",
    "seller-settings-inbox-add",
    "seller-settings-inbox-remove",
    "seller-settings-files-add",
    "seller-settings-files-remove",
    "seller-wallet-balance",
    "seller-wallet-tx",
    "seller-settings-zikaron",
    "seller-settings-zikaron-link",
    "seller-settings-zone",
    "seller-settings-cli-path",
    "seller-update-check",
    "seller-update-fetch",
    "seller-update-cancel",
    "seller-update-install",
    "seller-settings-update-check",
    "seller-settings-update-fetch",
    "seller-settings-update-small",
    "seller-settings-proxy",
    "seller-settings-token-add",
    "seller-settings-token-remove",
    "seller-settings-token-decimals",
    "seller-settings-company",
    "seller-settings-time-check",
    "seller-settings-past-cases",
    "seller-settings-unlisted",
    "seller-note-handle",
    "seller-export",
    "seller-seal",
    "seller-direct-check",
    "seller-direct-give-up",
    "seller-direct-resend",
    "seller-payways-set",
    "seller-fund-check",
    "seller-fund-setup",
    "seller-candidate-rename",
    "seller-product-listed",
    "seller-product-post",
    "seller-product-updates",
    "seller-product-refresh",
    "seller-product-revoke",
    "seller-product-delete",
    "seller-product-export-proposal",
    "seller-pending-bump",
    "seller-pending-void",
    "seller-order-label",
    "seller-deliver-save",
    "buyer-vault-derive",
    "buyer-vault-accounts",
    "buyer-payout-show",
    "buyer-open",
    "buyer-history",
    "buyer-order-sign",
    "buyer-pay",
    "buyer-deploy",
    "buyer-import",
    "buyer-list",
    "buyer-show",
    "buyer-complaint-open",
    "buyer-address-prove",
    "buyer-login-sign",
    "buyer-consent-send",
    "buyer-complaint-write",
    "buyer-confirm",
    "buyer-cancel",
    "buyer-attach",
    "buyer-offers",
    "buyer-dispute",
    "buyer-settle-sign",
    "buyer-settle",
    "buyer-commit",
    "buyer-advance",
    "buyer-redraw",
    "buyer-sweep",
    "buyer-link-pay",
    "buyer-withdraw-to",
    "buyer-wallet-balance",
    "buyer-wallet-send",
    "buyer-wallet-former-move",
    "seller-wallet-send",
    "seller-wallet-former-move",
    "buyer-wallet-tx",
    "buyer-expire",
    "buyer-seat-set",
    "buyer-settings-endpoints",
    "buyer-chain-list",
    "buyer-chain-check",
    "buyer-chain-add",
    "buyer-chain-remove",
    "buyer-chain-home",
    "buyer-settings-rest-add",
    "buyer-settings-rest-remove",
    "buyer-settings-log-index-add",
    "buyer-settings-log-index-remove",
    "buyer-settings-rest-mode",
    "buyer-settings-log-asks",
    "buyer-face-consent",
    "buyer-home-measure",
    "buyer-home-change",
    "buyer-home-move",
    "buyer-self-check",
    "buyer-note-list",
    "buyer-wallet-flows",
    "buyer-wallet-bridge",
    "buyer-wallet-bridge-next",
    "buyer-wallet-quote",
    "buyer-wallet-swap",
    "buyer-wallet-wrap",
    "buyer-wallet-unwrap",
    "buyer-wallet-allowance-revoke",
    "buyer-wallet-swap-cancel",
    "buyer-book-list",
    "buyer-book-add",
    "buyer-book-rename",
    "buyer-book-readdress",
    "buyer-book-remove",
    "buyer-shipto-list",
    "buyer-shipto-show",
    "buyer-shipto-add",
    "buyer-shipto-edit",
    "buyer-shipto-remove",
    "buyer-shipto-auto",
    "buyer-shipto-send",
    "buyer-order-label",
    "buyer-message-lines",
    "buyer-message-list",
    "buyer-message-inbox",
    "buyer-message-status",
    "buyer-message-read",
    "buyer-message-send",
    "buyer-message-send-file",
    "buyer-message-resend",
    "buyer-message-fetch",
    "buyer-message-mute",
    "buyer-message-receiving",
    "buyer-message-evidence",
    "buyer-settings-messages",
    "buyer-settings-inbox-add",
    "buyer-settings-inbox-remove",
    "buyer-settings-files-add",
    "buyer-settings-files-remove",
    "buyer-settings-zikaron",
    "buyer-settings-zikaron-link",
    "buyer-settings-zone",
    "buyer-settings-cli-path",
    "buyer-update-check",
    "buyer-update-fetch",
    "buyer-update-cancel",
    "buyer-update-install",
    "buyer-settings-update-check",
    "buyer-settings-update-fetch",
    "buyer-settings-update-small",
    "buyer-settings-proxy",
    "buyer-settings-token-add",
    "buyer-settings-token-remove",
    "buyer-settings-token-decimals",
    "buyer-settings-company",
    "buyer-settings-time-check",
    "buyer-settings-past-cases",
    "buyer-note-handle",
    "buyer-export",
    "buyer-seal",
    "buyer-direct-check",
    "buyer-direct-give-up",
    "buyer-direct-resend",
    "contract",
    "terms-export",
    "order-link-read",
    "seller-vault-list",
    "seller-home-stand",
    "seller-terms-hash",
    "seller-terms-check",
    "seller-link-encode",
    "seller-link-decode",
    "buyer-vault-list",
    "buyer-home-stand",
    "buyer-choose",
];

#[test]
fn the_tools_are_the_ones_listed_at_the_release_and_none_takes_a_secret() {
    let got: Vec<&str> = tools().into_iter().map(|(v, _)| v).collect();
    assert_eq!(got, AT_RELEASE, "the tools the rule lists are the ones the release listed, name by name and in order");
    for (verb, params) in tools() {
        for p in params {
            assert!(!deskwire::secret(p) && p != "key" && p != "passcode", "{verb} takes --{p}");
        }
    }
}

#[test]
fn the_write_tools_are_the_rows_the_door_takes_less_the_secret_and_the_key_turning() {
    for v in T.withheld {
        assert!(verbs::VERBS.contains(v), "{v} is a verb");
        if !homed(v) {
            assert!(["agent-pair", "agent-import"].contains(v) || verbs::accepts(v, false).is_some_and(|row| row.contains(&"passcode")), "{v}: withheld off the door because it takes a passcode");
        }
    }
    for (v, _) in verbs::HOME.iter() {
        let secret = schema::passcode_only(verbwire::split(v).map(|(_, x)| x).unwrap_or(v));
        assert_eq!(T.withheld.contains(v), secret || schema::rekeys(verbwire::split(v).map(|(_, x)| x).unwrap_or(v)), "{v}: held back exactly when it needs a secret or turns the key");
    }
    let writes = tools().into_iter().filter(|(v, _)| !read(v) && !T.door_reads.contains(v)).count();
    assert_eq!(writes, WRITE_TOOLS);
}

const WRITE_TOOLS: usize = 204;

#[test]
fn the_door_reads_are_the_rows_that_write_send_and_sign_nothing() {
    let want: Vec<&str> = verbs::HOME
        .iter()
        .map(|(v, _)| *v)
        .filter(|v| !T.withheld.contains(v) && verbwire::split(v).is_some_and(|(seat, x)| schema::door_reads(seat, x)))
        .collect();
    let mut have: Vec<&str> = T.door_reads.to_vec();
    let mut want = want;
    have.sort();
    want.sort();
    assert_eq!(have, want, "the door's reads are the read rows of the door");
    for v in T.door_reads {
        assert!(homed(v) && !read(v), "{v}: a row of the door, not a local read");
    }
    let tells: Vec<&str> = tools().into_iter().map(|(v, _)| v).filter(|v| verbwire::split(v).is_some_and(|(seat, x)| schema::tells_all(seat, x))).collect();
    assert_eq!(tells, ["buyer-shipto-show"], "the tools that answer in full what a list keeps back");
    for v in tells {
        let (seat, x) = verbwire::split(v).expect("a seat verb");
        assert!(!schema::counts_write(seat, x) && !T.door_reads.contains(&v) && !read(v), "{v}: victim: a buyer whose client lets a read-only tool run unasked and hands an agent the whole address");
        assert!(row(v, false).contains(&"passcode"), "{v} opens the vault");
    }
}

#[test]
fn the_read_tools_write_nothing_and_withhold_flags_of_their_row() {
    assert_eq!(T.reads.len(), 12);
    for &(verb, withheld) in T.reads {
        assert!(!homed(verb), "{verb} is not a desktop verb");
        if let Some((seat, v)) = verbwire::split(verb) {
            assert!(!schema::door_takes(seat, v) && !schema::sends(seat, v), "{verb} writes or sends");
            assert!(!schema::signs(seat, v, &[]), "{verb} signs");
        }
        for f in withheld {
            assert!(row(verb, false).contains(f), "{verb} withholds --{f}, a flag of its row");
        }
    }
    assert_eq!(T.writes_too, ["terms-export"], "a read tool that writes a file the caller names is no read-only tool");
    for v in T.writes_too {
        assert!(T.reads.iter().any(|(r, _)| r == v), "{v} writes too, so it is a read row first");
    }
    assert!(T.home_optional.is_empty() && T.as_home.is_empty() && T.joined.is_empty());
}

#[test]
fn no_tool_takes_a_secret() {
    for (verb, params) in tools() {
        for p in params {
            assert!(!deskwire::secret(p) && p != "key" && p != "passcode", "{verb} takes --{p}");
        }
    }
}

#[test]
fn the_senders_are_the_tools_that_send() {
    for (verb, _) in tools() {
        let sends = verbwire::split(verb).is_some_and(|(seat, v)| schema::sends(seat, v)) || verb == "seller-receipt-paste";
        assert_eq!(T.sends.contains(&verb), sends, "{verb}");
    }
    for v in T.sends {
        assert!(tools().iter().any(|(t, _)| t == v), "{v} is a tool");
    }
}

#[test]
fn the_paths_are_the_flags_of_type_path() {
    let mut listed: Vec<&str> = T.paths.iter().map(|(t, p)| {
        assert!(t.is_empty(), "a path for any tool");
        *p
    }).collect();
    let mut typed: Vec<&str> = tools().into_iter().flat_map(|(_, ps)| ps).filter(|p| *p == verbs::HOME_FLAG || schema::is_path(p)).collect();
    listed.sort_unstable();
    typed.sort_unstable();
    typed.dedup();
    assert_eq!(listed, typed);
}

#[test]
fn every_tool_requires_only_parameters_it_has_and_each_of_them_once() {
    use eravon::json::Value;
    let list = eravon_cli::mcp::listed(&T);
    let listed = list.member("tools").and_then(Value::as_arr).expect("tools");
    assert_eq!(listed.len(), AT_RELEASE.len());
    let mut held = 0;
    for tool in listed {
        let name = tool.member("name").and_then(Value::as_str).expect("a name");
        let input = tool.member("inputSchema").expect("an input schema");
        let Some(Value::Obj(props)) = input.member("properties") else { panic!("properties of {name}") };
        let required: Vec<&str> = match input.member("required") {
            Some(r) => r.as_arr().expect("a list").iter().map(|x| x.as_str().expect("a name")).collect(),
            None => continue,
        };
        for (i, p) in required.iter().enumerate() {
            assert!(props.iter().any(|(k, _)| k == p), "{name} requires {p}, which it does not take");
            assert!(!required[..i].contains(p), "{name} requires {p} twice; victim: a user whose AI client drops the whole tool, as the schema is refused");
        }
        held += 1;
    }
    assert!(held > 200, "the tools that require something are looked at: {held}");
}

#[test]
fn every_tool_says_its_sentence() {
    for (v, _) in tools() {
        assert!(!(T.told)(v).is_empty(), "{v} says its sentence");
    }
}

#[test]
fn the_tools_of_buying_and_selling_say_each_parameter_they_cannot_go_without() {
    let must: [(&str, &[&str]); 19] = [
        ("seller-receipt-paste", &["receipt", "sentFor"]),
        ("seller-watch", &["id", "scan"]),
        ("seller-deploy", &["id"]),
        ("seller-expire", &["id", "seller-advance"]),
        ("seller-claim", &["instance", "case", "manifest-dir", "note", "seller-message-send"]),
        ("seller-refund", &["instance"]),
        ("seller-advance", &["instance", "case", "seat"]),
        ("seller-redraw", &["instance"]),
        ("seller-order-show", &["instance"]),
        ("buyer-show", &["instance", "detail.shipTo", "detail.delivery"]),
        ("buyer-open", &["link"]),
        ("buyer-link-pay", &["link", "candidate", "payout", "count", "gasless"]),
        ("buyer-confirm", &["instance"]),
        ("buyer-cancel", &["id"]),
        ("buyer-dispute", &["instance"]),
        ("buyer-advance", &["instance", "case", "seat"]),
        ("buyer-expire", &["id", "buyer-advance"]),
        ("buyer-shipto-auto", &["on true", "send true"]),
        ("buyer-shipto-send", &["instance", "label"]),
    ];
    let listed: Vec<(&str, Vec<&str>)> = tools();
    for (tool, words) in must {
        let of_params: String = listed.iter().find(|(v, _)| *v == tool).map(|(_, ps)| ps.iter().map(|p| format!("{p}: {} ", (T.says)(tool, p).map(|(_, zh, en)| eravon_cli::out::say(zh, en)).unwrap_or_default())).collect()).unwrap_or_default();
        let said = &format!("{} {of_params}", (T.told)(tool));
        let (_, params) = listed.iter().find(|(v, _)| *v == tool).unwrap_or_else(|| panic!("{tool} is a tool"));
        assert!(words.iter().all(|w| said.contains(w)), "victim: an agent that learns what {tool} needs one refusal at a time: {said}");
        for w in words.iter().filter(|w| w.chars().all(|c| c.is_ascii_lowercase() || c == '-') && !w.starts_with("seller-") && !w.starts_with("buyer-")) {
            assert!(params.contains(w), "{tool} is told of {w}, which it does not take: {params:?}");
        }
    }
}

#[test]
fn a_parameter_says_it_takes_a_path_exactly_where_a_relative_path_is_refused() {
    use eravon::json::Value;
    let list = eravon_cli::mcp::listed(&T);
    let tools = list.member("tools").and_then(Value::as_arr).expect("tools");
    let mut described = 0;
    for tool in tools {
        let name = tool.member("name").and_then(Value::as_str).expect("a name");
        let Some(Value::Obj(props)) = tool.member("inputSchema").and_then(|s| s.member("properties")) else { panic!("properties of {name}") };
        for (param, schema) in props {
            let given = if schema.member("type").and_then(Value::as_str) == Some("array") { Value::Arr(vec![Value::Str("relative".into())]) } else { Value::Str("relative".into()) };
            let mut call = vec![(param.clone(), given)];
            let home = eravon_cli::verbs::HOME_FLAG;
            let home_needed = tool.member("inputSchema").and_then(|s| s.member("required")).and_then(Value::as_arr).is_some_and(|r| r.iter().any(|x| x.as_str() == Some(home)));
            if param != home && home_needed {
                call.insert(0, (home.to_string(), Value::Str(if cfg!(windows) { r"C:\h" } else { "/h" }.into())));
            }
            let refused = matches!(eravon_cli::mcp::argv_of(&T, name, &call, false), Some(Err(e)) if e.contains(eravon_cli::out::Said::McpAbsolute.text()));
            let said = schema.member("description").and_then(Value::as_str);
            let path_said = said.is_some_and(|x| x.contains("本机上的绝对路径;") || x.to_lowercase().contains("absolute path on this machine;"));
            assert_eq!(path_said, refused, "{name} {param}: {schema:?}");
            let says = eravon_cli::flagsays::says(name, param);
            assert_eq!(says.map(|(k, _, _)| k == eravon_cli::verbs::Takes::Path), Some(refused), "{name} {param}: the flag table says so too");
            assert!(says.is_some_and(|(_, zh, en)| !zh.is_empty() && !en.is_empty()), "{name} {param} says what it is in both languages");
            described += usize::from(path_said);
            let mut kept: Vec<&String> = match schema {
                Value::Obj(m) => m.iter().map(|(k, _)| k).filter(|k| !["description", "enum"].contains(&k.as_str())).collect(),
                _ => Vec::new(),
            };
            kept.sort();
            assert!(kept == ["type"] || kept == ["items", "type"], "{name} {param}: one type, or a list of one");
        }
    }
    assert!(described > 0, "some parameter takes a path");
}
