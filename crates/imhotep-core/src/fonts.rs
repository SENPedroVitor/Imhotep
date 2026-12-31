// Shared by Iced, cosmic-text and the headless renderer. Keep the family names
// in sync with the OpenType name tables, including the space in JetBrains Mono.
pub const INTER: &[u8] = include_bytes!("../../../public/fonts/Inter.ttf");
pub const MONO: &[u8] = include_bytes!("../../../public/fonts/JetBrainsMono.ttf");
pub const EDITORIAL: &[u8] = include_bytes!("../../../public/fonts/Newsreader.ttf");
pub const FACES: [(&str, &[u8]); 3] = [
    ("Inter", INTER),
    ("JetBrains Mono", MONO),
    ("Newsreader", EDITORIAL),
];

// The canvas selects exact weight matches. Static bold faces prevent fallback to unrelated system fonts.
pub const BOLD: [&[u8]; 3] = [
    include_bytes!("../../../public/fonts/Inter-Bold.ttf"),
    include_bytes!("../../../public/fonts/JetBrainsMono-Bold.ttf"),
    include_bytes!("../../../public/fonts/Newsreader-Bold.ttf"),
];
