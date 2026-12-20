//! Emit the static subset of the view contract at packaging time.
use am_bench::hardware::{BOARD as b, ROD as r, SCOPE, SUPPLY};
fn main() {
    let mut attributes = serde_json::json!({"board":{"width":b.width_mm,"depth":b.depth_mm,"pitch":b.pitch_mm,
        "top":b.deck_mm,"columns":b.columns,"holes":b.apertures()},
        "rod":{"diameter":r.diameter_mm,"length":r.length_mm,"primary":r.primary,"secondary":r.secondary},
        "scope":{"width":SCOPE.surface.width,"height":SCOPE.surface.height},
        "supply":{"width":SUPPLY.surface.width,"height":SUPPLY.surface.height}});
    if std::env::args().any(|x| x == "--wired") {
        use am_bench::fixture::{BenchWiring, Fixture, S9018Bench};
        let wiring = BenchWiring::default();
        let cfg = S9018Bench::Pair
            .configuration(wiring.spacing_mm, 2)
            .unwrap();
        attributes["layouts"] = serde_json::json!([
            [S9018Bench::Pair.index(), "两级"],
            [S9018Bench::Triple.index(), "三级"]
        ]);
        let bench = Fixture::load(&cfg).unwrap();
        attributes["rod"]["secondary"] = cfg.changes["secondary_turns"].into();
        attributes["rod"]["secondaryStart"] =
            bench.get("winding.secondary.0")["route"][0][0].clone();
        attributes["wiring"] = serde_json::json!({"leadSpacing": wiring.spacing_mm, "extension":wiring.extension, "collectorLead":wiring.collector_lead});
        attributes["tap"] = bench.tap.into();
    }
    println!("{attributes}");
}
