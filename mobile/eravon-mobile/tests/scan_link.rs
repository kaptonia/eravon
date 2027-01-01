#[test]
fn a_scanned_text_is_a_payment_link_by_the_doors_own_reading_and_nothing_else_is() {
    let body = "MDEyMzQ1Njc4OQ";
    let link = format!("eravon://open?e={body}");
    assert!(eravon_mobile::is_pay_link(link.clone()), "victim: a buyer whose scanned payment link is not opened");
    assert!(eravon_mobile::is_pay_link(format!("  {link}\n")), "the code's own spaces are not the link's");
    let call = format!("{}{body}{}{}", eravon_literals::literals::PREFIX_LAUNCH, eravon_literals::literals::LAUNCH_BACK, "aHR0cHM6Ly9zaG9wLmV4YW1wbGUv");
    assert!(eravon_mobile::is_pay_link(call), "a call form carries the link it pays");
    for not in ["https://shop.example/item/1", "eravon://settle?s=AAAA", "eravon://open?e=", "", "WIFI:S:home;T:WPA;P:secret;;"] {
        assert!(!eravon_mobile::is_pay_link(not.to_string()), "victim: a buyer sent to a payment page by a code that is not a link: {not:?}");
    }
    let long = "x".repeat(1 << 20);
    assert!(!eravon_mobile::is_pay_link(long), "a megabyte of junk is no link");
}
