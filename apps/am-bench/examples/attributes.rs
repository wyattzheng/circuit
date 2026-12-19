//! Emit the static subset of the view contract at packaging time.
use am_bench::hardware::{BOARD as b, ROD as r, SCOPE, SUPPLY};
fn main() {
    println!(
        r#"{{
        "board":{{"width":{},"depth":{},"pitch":{},"top":{},"columns":{},"holes":{:?}}},
        "rod":{{"diameter":{},"length":{},"primary":{},"secondary":{}}},
        "scope":{{"width":{},"height":{}}},
        "supply":{{"width":{},"height":{}}}
    }}"#,
        b.width_mm,
        b.depth_mm,
        b.pitch_mm,
        b.deck_mm,
        b.columns,
        b.apertures(),
        r.diameter_mm,
        r.length_mm,
        r.primary,
        r.secondary,
        SCOPE.surface.width,
        SCOPE.surface.height,
        SUPPLY.surface.width,
        SUPPLY.surface.height
    );
}
