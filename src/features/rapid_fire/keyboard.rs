// Positions and sizes are in standard key widths. Each run occupies one row
// within a keyboard cluster. A tall key spans the following row as well.
pub(super) struct Key(pub &'static str, pub u16, pub f32, pub f32);
const fn key(label: &'static str, scan: u16) -> Key {
    Key(label, scan, 1.0, 1.0)
}
const fn wide(label: &'static str, scan: u16, width: f32) -> Key {
    Key(label, scan, width, 1.0)
}

pub(super) const ROWS: &[(f32, f32, &[Key])] = &[
    (0.0, 0.0, &[key("Esc", 0x01)]),
    (
        2.0,
        0.0,
        &[
            key("F1", 0x3b),
            key("F2", 0x3c),
            key("F3", 0x3d),
            key("F4", 0x3e),
        ],
    ),
    (
        6.5,
        0.0,
        &[
            key("F5", 0x3f),
            key("F6", 0x40),
            key("F7", 0x41),
            key("F8", 0x42),
        ],
    ),
    (
        11.0,
        0.0,
        &[
            key("F9", 0x43),
            key("F10", 0x44),
            key("F11", 0x57),
            key("F12", 0x58),
        ],
    ),
    (
        15.5,
        0.0,
        &[key("PrtSc", 0x0), key("ScrLk", 0x0), key("Pause", 0x0)],
    ),
    (
        0.0,
        1.5,
        &[
            key("`", 0x29),
            key("1", 0x02),
            key("2", 0x03),
            key("3", 0x04),
            key("4", 0x05),
            key("5", 0x06),
            key("6", 0x07),
            key("7", 0x08),
            key("8", 0x09),
            key("9", 0x0a),
            key("0", 0x0b),
            key("-", 0x0c),
            key("=", 0x0d),
            wide("Backspace", 0x0e, 2.0),
        ],
    ),
    (
        15.5,
        1.5,
        &[key("Ins", 0x152), key("Home", 0x147), key("PgUp", 0x149)],
    ),
    (
        19.0,
        1.5,
        &[
            key("Num", 0x0),
            key("/", 0x135),
            key("*", 0x37),
            key("-", 0x4a),
        ],
    ),
    (
        0.0,
        2.5,
        &[
            wide("Tab", 0x0f, 1.5),
            key("Q", 0x10),
            key("W", 0x11),
            key("E", 0x12),
            key("R", 0x13),
            key("T", 0x14),
            key("Y", 0x15),
            key("U", 0x16),
            key("I", 0x17),
            key("O", 0x18),
            key("P", 0x19),
            key("[", 0x1a),
            key("]", 0x1b),
            wide("\\", 0x2b, 1.5),
        ],
    ),
    (
        15.5,
        2.5,
        &[key("Del", 0x153), key("End", 0x14f), key("PgDn", 0x151)],
    ),
    (
        19.0,
        2.5,
        &[
            key("7", 0x47),
            key("8", 0x48),
            key("9", 0x49),
            Key("+", 0x4e, 1.0, 2.0),
        ],
    ),
    (
        0.0,
        3.5,
        &[
            wide("Caps Lock", 0x0, 1.75),
            key("A", 0x1e),
            key("S", 0x1f),
            key("D", 0x20),
            key("F", 0x21),
            key("G", 0x22),
            key("H", 0x23),
            key("J", 0x24),
            key("K", 0x25),
            key("L", 0x26),
            key(";", 0x27),
            key("'", 0x28),
            wide("Enter", 0x1c, 2.25),
        ],
    ),
    (19.0, 3.5, &[key("4", 0x4b), key("5", 0x4c), key("6", 0x4d)]),
    (
        0.0,
        4.5,
        &[
            wide("Shift", 0x0, 2.25),
            key("Z", 0x2c),
            key("X", 0x2d),
            key("C", 0x2e),
            key("V", 0x2f),
            key("B", 0x30),
            key("N", 0x31),
            key("M", 0x32),
            key(",", 0x33),
            key(".", 0x34),
            key("/", 0x35),
            wide("Shift", 0x0, 2.75),
        ],
    ),
    (16.5, 4.5, &[key("↑", 0x148)]),
    (
        19.0,
        4.5,
        &[
            key("1", 0x4f),
            key("2", 0x50),
            key("3", 0x51),
            Key("Enter", 0x11c, 1.0, 2.0),
        ],
    ),
    (
        0.0,
        5.5,
        &[
            wide("Ctrl", 0x0, 1.25),
            wide("Win", 0x0, 1.25),
            wide("Alt", 0x0, 1.25),
            wide("Space", 0x39, 6.25),
            wide("Alt", 0x0, 1.25),
            wide("Win", 0x0, 1.25),
            wide("Menu", 0x0, 1.25),
            wide("Ctrl", 0x0, 1.25),
        ],
    ),
    (
        15.5,
        5.5,
        &[key("←", 0x14b), key("↓", 0x150), key("→", 0x14d)],
    ),
    (19.0, 5.5, &[wide("0", 0x52, 2.0), key(".", 0x53)]),
];

pub fn selectable(scan: u16) -> bool {
    scan != 0
        && ROWS
            .iter()
            .any(|(_, _, keys)| keys.iter().any(|k| k.1 == scan))
}
