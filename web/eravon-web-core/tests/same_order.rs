#[path = "../../../crates/eravon-order-form/tests/common/same.rs"]
mod same;
mod sides;

#[test]
fn the_web_core_signs_what_the_command_line_signs() {
    let file = include_bytes!("../../../crates/eravon-order-form/tests/fixtures/orders.json");
    let (count, off) = same::check(file, &sides::SIDE);
    assert!(count > 40, "{count}");
    assert!(off.is_empty(), "victim: a web buyer whose receipt the seller refuses, or who pays into an address no case opens at:\n{}", off.join("\n"));
}
