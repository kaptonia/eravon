pub const ANCHORS: &str = "0x36Ea8A857a5FE813429d4D9947000C644A88809A";

pub const FROM: [(u64, &str, u64); 7] = [
    (1, ANCHORS, 26_087_229),
    (11_155_111, "0xC29410B882c4C3b77e33659d2f06ac563e7B08a3", 11_715_660),
    (11_155_420, ANCHORS, 52_436_763),
    (42_161, ANCHORS, 511_445_184),
    (10, ANCHORS, 157_735_914),
    (8_453, ANCHORS, 52_140_621),
    (84_532, ANCHORS, 74_004_532),
];

pub fn anchors_from(chain_id: u64, registry: &str) -> Option<u64> {
    FROM.iter().filter(|(c, r, _)| *c == chain_id && r.eq_ignore_ascii_case(registry)).map(|(_, _, b)| *b).min()
}
