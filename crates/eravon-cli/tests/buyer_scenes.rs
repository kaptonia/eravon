#[path = "../../eravon-buyer/tests/common/scenes.rs"]
mod scenes;
#[path = "../../eravon-buyer/tests/common/world.rs"]
mod world;
#[path = "common/desk.rs"]
mod desk;

#[test]
fn the_desktop_says_what_was_frozen_in_every_scene() {
    let (count, off) = scenes::off(include_bytes!("../../eravon-buyer/tests/fixtures/worlds.json"), include_str!("../../eravon-buyer/tests/fixtures/scenes.json"), &desk::SIDE);
    desk::cleared();
    assert!(count > 40, "{count}");
    assert!(off.is_empty(), "victim: a buyer told on one of the two sides what the other does not say:\n{}", off.join("\n"));
}
