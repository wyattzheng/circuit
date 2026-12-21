use crate::hardware::{BENCH_SUPPLY, BOARD, ROD};
use circuit_core::Point as P;
use circuit_view::{Bounds as B, Framing};

/// Use the current pose of the supply. The cable deliberately continues off the desk.
pub fn overview(aspect: f64, supply_x: f64, scope_x: f64, clip_z: f64) -> Framing {
    let deck = BOARD.width_mm / 2.;
    let half = ROD.length_mm / 2.;
    let mut objects = [
        B(P(-deck, 0., -28.), P(deck, 39., 28.)),
        B(P(-half, 0., -75.), P(half, 20., -61.)),
        B(P(-173., 0., -46.), P(-99., 60., 10.)),
        B(P(112., 0., -86.), P(198., 42., 84.)),
        B(P(supply_x - 50., 0., 63.), P(supply_x + 52., 29., 113.)),
        B(P(40., 20., -106.), P(149., 48., -64.)),
    ];
    if scope_x < 0. {
        objects[3] = B(P(scope_x - 44., 0., -92.), P(scope_x + 44., 48., 84.));
        objects[5] = B(
            P(scope_x + 17., 10., -117.),
            P(100., 123., 72_f64.max(clip_z)),
        );
    }
    if supply_x > 0. {
        let z_dp = BENCH_SUPPLY[2];
        objects[4] = B(
            P(supply_x - 67., 0., z_dp - 25.),
            P(supply_x + 54., 31., z_dp + 25.),
        );
    }
    let portrait = aspect < 0.86;
    let yaw = if portrait { 1.39 } else { 0.19 };
    let pitch = if portrait { 1.02 } else { 0.96 };
    Framing::fit(
        &objects,
        yaw,
        pitch,
        26_f64.to_radians(),
        aspect,
        if portrait { 0.93 } else { 0.90 },
    )
}
