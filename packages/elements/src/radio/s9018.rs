use crate::Capacitor;
use circuit_core::{Element, Result, Stamp, Var};
const Q: f64 = 1.602176634e-19;
pub struct S9018 {
    pub hfe: f64,
    pub celsius: f64,
}
impl S9018 {
    pub fn parameters(&self) -> [f64; 4] {
        let vt0 = 1.380649e-23 * 298.15 / Q;
        let ratio = (self.celsius + 273.15) / 298.15;
        let vt = vt0 * ratio;
        let saturation = 3e-15 * ratio.powi(3) * (1.11 / vt * (ratio - 1.)).exp();
        let leak = 8e-13 * (saturation / 3e-15).sqrt() / ratio.powf(1.5);
        // hFE is specified at Ic=1 mA, Vce=5 V at room temperature.
        let (mut a, mut b) = (0.3, 0.8);
        for _ in 0..55 {
            let v = (a + b) * 0.5;
            let f = 3e-15 * (v / vt0).exp_m1();
            let r = 3e-15 * ((v - 5.) / vt0).exp_m1();
            let q = (1. + (1. + 4. * (f / 0.25 + r / 0.01)).sqrt()) / 2.;
            let ic = (f - r) * (1. - (v - 5.) / 75.) / q
                - r / 0.3
                - 8e-13 * ((v - 5.) / (2. * vt0)).exp_m1();
            if ic < 0.001 { a = v } else { b = v }
        }
        let beta = 3e-15 * (a / vt0).exp_m1()
            / (0.001 / self.hfe
                - 8e-13 * ((a / (2. * vt0)).exp_m1() + ((a - 5.) / (2. * vt0)).exp_m1()));
        [vt, saturation, beta * ratio.powf(1.5), leak]
    }
}
impl Element for S9018 {
    fn ports(&self) -> usize {
        3
    }
    fn stamp(&self, id: &str, p: &[Var], s: &mut dyn Stamp) -> Result<()> {
        let [t, i, b, l] = self.parameters();
        if !(b > 0. && t > 0.) {
            return Err("invalid transistor parameters".into());
        }
        s.law(
            id,
            &[(p[0].clone(), p[2].clone()), (p[1].clone(), p[2].clone())],
            std::rc::Rc::new(Bipolar {
                vt: t,
                sat: i,
                beta: b,
                leak: l,
            }),
            &[0.64, 3.8],
        );
        Ok(())
    }
    fn at_bias(&self, id: &str, p: &[Var], v: &[f64], i: &[f64], s: &mut dyn Stamp) -> Result<()> {
        for k in 0..2 {
            s.noise(
                id,
                &[(p[k].clone(), 1.), (p[2].clone(), -1.)],
                2. * Q * i[k].abs(),
            )
        }
        let [vt, sat, ..] = self.parameters();
        let (be, bc) = (v[0], v[0] - v[1]);
        let cj = |v: f64, c: f64, a: f64| {
            c * (1. - v / 0.8).max(0.5).powf(-a) * (1. + (v - 0.4).max(0.) * a / 0.4)
        };
        let f = sat * (be / vt).min(37.).exp();
        let tf = 110e-12 * (1. + 3. * (bc / 2.448).min(0.).exp() * (f / (f + 0.013)).powi(2));
        let cbe = cj(be, 1.5e-12, 0.5) + tf * f / vt;
        let cbc = cj(bc, 1.8e-12, 0.15) + 2e-9 * sat * (bc / vt).min(37.).exp() / vt;
        Capacitor(cbe).stamp(id, &[p[0].clone(), p[2].clone()], s)?;
        Capacitor(cbc).stamp(id, &p[..2], s)
    }
}

use circuit_core::{PortLaw, Trial};
struct Bipolar {
    vt: f64,
    sat: f64,
    beta: f64,
    leak: f64,
}
impl Bipolar {
    fn currents(&self, be: f64, ce: f64) -> [f64; 2] {
        let bc = be - ce;
        let x = (be / self.vt).min(37.);
        let y = (bc / self.vt).min(37.);
        let f = self.sat * libm::expm1(x);
        let r = self.sat * libm::expm1(y);
        let q = (1. + (1. + 4. * (f / 0.25 + r / 0.01)).max(0.).sqrt()) / 2.;
        let forward = f / self.beta + self.leak * libm::expm1(x / 2.);
        let reverse = r / 0.3 + self.leak * libm::expm1(y / 2.);
        [forward + reverse, (f - r) * (1. - bc / 75.) / q - reverse]
    }
}
impl PortLaw for Bipolar {
    fn width(&self) -> usize {
        2
    }
    fn dc(&self, v: &[f64], out: &mut [f64]) {
        out[..2].copy_from_slice(&self.currents(v[0], v[1]));
        let h = 1e-6;
        for k in 0..2 {
            let mut x = [v[0], v[1]];
            x[k] = v[k] + h;
            let r = self.currents(x[0], x[1]);
            x[k] = v[k] - h;
            let l = self.currents(x[0], x[1]);
            for i in 0..2 {
                out[2 + i * 2 + k] = (r[i] - l[i]) / (2. * h)
            }
        }
    }
    fn incremental(&self, t: Trial<'_>, out: &mut [f64]) -> f64 {
        let be = t.bias[0] + t.delta[0];
        let bc = be - t.bias[1] - t.delta[1];
        let ef = (be / self.vt).min(37.).exp();
        let er = (bc / self.vt).min(37.).exp();
        let f = self.sat * (ef - 1.);
        let r = self.sat * (er - 1.);
        let df = self.sat * ef / self.vt;
        let dr = self.sat * er / self.vt;
        let af = self.leak * ef.sqrt();
        let ar = self.leak * er.sqrt();
        let ibf = f / self.beta + af - self.leak;
        let ibr = r / 0.3 + ar - self.leak;
        let dbf = df / self.beta + af / (2. * self.vt);
        let dbr = dr / 0.3 + ar / (2. * self.vt);
        let root = (1. + 4. * (f / 0.25 + r / 0.01)).max(1e-18).sqrt();
        let q = (1. + root) / 2.;
        let scale = (1. - bc / 75.) / q;
        let ic = (f - r) * scale;
        let cf = df * scale - ic * df / (q * root * 0.25);
        let cr = -dr * scale - (f - r) / (75. * q) - ic * dr / (q * root * 0.01) - dbr;
        out.copy_from_slice(&[
            ibf + ibr - t.current[0],
            ic - ibr - t.current[1],
            dbf + dbr,
            -dbr,
            cf + cr,
            -cr,
        ]);
        // DC uses expm1, while the fast transient law reuses exp and sqrt.
        // At exactly zero deviation their last-bit difference must not inject
        // a leakage current into an otherwise undisturbed unstable circuit.
        if t.delta == [0., 0.] {
            out[..2].fill(0.);
        }
        0.
    }
    fn damping(&self, d: &[f64], bdf: bool) -> f64 {
        let x = d[1] - d[0];
        d[0].abs().max(if bdf { x.abs() } else { x }) / 0.06
    }
}
