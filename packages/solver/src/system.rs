//! Generic modified nodal analysis. The graph is expanded by Circuit. Numerical
//! iteration operates only on matrices, port projections and scalar laws.
use crate::Result;
use crate::{axpy, checked, dot, ensure, linear::Factor};

fn norm(x: &[f64]) -> f64 {
    x.iter().fold(0f64, |a, v| a.max(v.abs()))
}
fn project(rows: &[f64], x: &[f64]) -> Vec<f64> {
    if x.is_empty() {
        return Vec::new();
    }
    rows.chunks_exact(x.len()).map(|r| dot(r, x)).collect()
}
fn transfer(u: &[f64], v: &[f64], n: usize) -> Vec<f64> {
    u.chunks_exact(n).flat_map(|r| project(v, r)).collect()
}
fn check_energy(e: &[f64], n: usize) -> Result<()> {
    let mut a = e.to_vec();
    for i in 0..n {
        ensure(a[i * n + i] >= -1e-14, "无源储能矩阵无效")?;
        for j in i + 1..n {
            if a[j * n + i] == 0. {
                continue;
            }
            if a[i * n + i] <= 0. {
                ensure(a[j * n + i].abs() <= 1e-14, "非法互感")?;
                continue;
            }
            let f = a[j * n + i] / a[i * n + i];
            for k in j..n {
                a[k * n + j] -= f * a[k * n + i]
            }
        }
    }
    Ok(())
}

use circuit_core::Block;
fn validate(laws: &[Block], width: usize) -> Result<()> {
    let mut offset = 0;
    for b in laws {
        ensure(
            b.start == offset && b.model.width() > 0,
            "invalid port order",
        )?;
        offset = offset
            .checked_add(b.model.width())
            .ok_or("port count overflow")?;
    }
    ensure(offset == width, "invalid port width")
}
struct Point {
    v: Vec<f64>,
    current: Vec<f64>,
    jac: Vec<f64>,
    excess: Vec<f64>,
}
fn evaluate(program: &[Block], x: &[f64]) -> Result<Point> {
    let n = x.len();
    let mut current = vec![0.; n];
    let mut jac = vec![0.; n * n];
    for law in program {
        let (a, m) = (law.start, law.model.width());
        if a >= n {
            break;
        }
        ensure(a + m <= n, "端口分组不完整")?;
        let mut y = vec![0.; m + m * m];
        law.model.dc(&x[a..a + m], &mut y);
        current[a..a + m].copy_from_slice(&y[..m]);
        for i in 0..m {
            let start = (a + i) * n + a;
            jac[start..start + m].copy_from_slice(&y[m + i * m..m + i * m + m]);
        }
    }
    Ok(Point {
        v: x.to_vec(),
        excess: current.clone(),
        current,
        jac,
    })
}
fn newton(
    program: &[Block],
    target: &[f64],
    z: &[f64],
    mut v: Vec<f64>,
    op: Option<&Point>,
) -> Result<Point> {
    let n = v.len();
    for _ in 0..240 {
        let mut a = evaluate(program, &v)?;
        if let Some(base) = op {
            let mut delta = v.clone();
            axpy(&mut delta, &base.v, -1.);
            axpy(&mut a.excess, &base.current, -1.);
            axpy(&mut a.excess, &project(&base.jac, &delta), -1.);
            axpy(&mut a.jac, &base.jac, -1.);
        }
        let mut r = v.clone();
        axpy(&mut r, target, -1.);
        axpy(&mut r, &project(z, &a.excess), 1.);
        ensure(r.iter().all(|x| x.is_finite()), "非线性残差非有限")?;
        if norm(&r) < 2e-11 {
            return Ok(a);
        }
        let mut h = vec![0.; n * n];
        for i in 0..n {
            for k in 0..n {
                axpy(
                    &mut h[i * n..(i + 1) * n],
                    &a.jac[k * n..(k + 1) * n],
                    z[i * n + k],
                )
            }
            h[i * n + i] += 1.;
        }
        Factor::new(h, n)?.apply(&mut r);
        let size = norm(&r);
        if size < 2e-13 {
            return Ok(a);
        }
        axpy(&mut v, &r, -1. / (size / 0.25).max(1.))
    }
    Err(String::from("非线性迭代未收敛"))
}

pub fn operating_point(
    a: &[f64],
    e: &[f64],
    d: &[f64],
    u: &[f64],
    laws: &[Block],
    seed: &[f64],
) -> Result<Vec<f64>> {
    let n = d.len();
    let w = seed.len();
    ensure(
        n > 0 && a.len() == n * n && e.len() == n * n && u.len() % n == 0 && w <= u.len() / n,
        "直流矩阵维度不符",
    )?;
    check_energy(e, n)?;
    validate(laws, u.len() / n)?;
    let lu = Factor::new(a.to_vec(), n)?;
    let mut x = d.to_vec();
    lu.apply(&mut x);
    let direct = &u[..n * w];
    let mut v = direct.to_vec();
    for row in v.chunks_exact_mut(n) {
        lu.apply(row)
    }
    let dc = newton(
        laws,
        &project(direct, &x),
        &transfer(direct, &v, n),
        seed.to_vec(),
        None,
    )?;
    let mut linear = a.to_vec();
    for (i, row) in direct.chunks_exact(n).enumerate() {
        axpy(&mut x, &v[i * n..(i + 1) * n], -dc.current[i]);
        for (j, col) in direct.chunks_exact(n).enumerate() {
            let k = dc.jac[i * w + j];
            if k == 0. {
                continue;
            }
            for (l, &y) in row.iter().enumerate() {
                if y != 0. {
                    axpy(&mut linear[l * n..(l + 1) * n], col, k * y)
                }
            }
        }
    }
    let mut bias = project(u, &x);
    bias[w..].fill(0.);
    let op = evaluate(laws, &bias)?;
    linear.extend(x);
    linear.extend(dc.v);
    linear.extend(dc.current);
    linear.extend(bias);
    linear.extend(op.current);
    linear.extend(op.jac);
    checked(linear)
}

// Consistent initial data for a singular E. Solve the algebraic constraints
// on the null space without impulsively charging any stored state.
fn initial(a: &[f64], e: &[f64], force: &[f64], u: &[f64]) -> Result<(Vec<f64>, Vec<f64>)> {
    let n = force.len();
    let mut r = e.to_vec();
    let mut piv = vec![];
    let mut free = vec![];
    for j in 0..n {
        let i = piv.len();
        let mut p = i;
        for k in i + 1..n {
            if r[k * n + j].abs() > r[p * n + j].abs() {
                p = k
            }
        }
        if r[p * n + j].abs() < 1e-20 {
            free.push(j);
            continue;
        }
        for k in 0..n {
            r.swap(p * n + k, i * n + k)
        }
        let (top, tail) = r.split_at_mut((i + 1) * n);
        let row = &top[i * n..];
        for t in tail.chunks_exact_mut(n) {
            let s = -t[j] / row[j];
            axpy(t, row, s)
        }
        piv.push(j)
    }
    let m = free.len();
    if m == 0 {
        return Ok((vec![0.; n], vec![0.; u.len()]));
    }
    let mut basis = vec![0.; m * n];
    for (v, j) in basis.chunks_exact_mut(n).zip(free) {
        v[j] = 1.;
        for (i, &k) in piv.iter().enumerate().rev() {
            let row = &r[i * n..(i + 1) * n];
            v[k] = -dot(row, v) / row[k]
        }
    }
    let mut block = vec![0.; m * m];
    for (i, v) in basis.chunks_exact(n).enumerate() {
        for (j, x) in project(&basis, &project(a, v)).into_iter().enumerate() {
            block[j * m + i] = x
        }
    }
    let lu = Factor::new(block, m)?;
    let apply = |rhs: &[f64]| {
        let mut x = project(&basis, rhs);
        lu.apply(&mut x);
        let mut out = vec![0.; n];
        for (s, v) in x.into_iter().zip(basis.chunks_exact(n)) {
            axpy(&mut out, v, s)
        }
        out
    };
    Ok((apply(force), u.chunks_exact(n).flat_map(apply).collect()))
}
#[allow(clippy::too_many_arguments)]

pub fn transient(
    n: u32,
    a: &[f64],
    e: &[f64],
    k: &[f64],
    f: &[f64],
    u: &[f64],
    laws: &[Block],
    op: &[f64],
    forces: &[f64],
    observe: &[f64],
    previous: &[f64],
) -> Result<Vec<f64>> {
    let n = n as usize;
    ensure(
        n > 0
            && [a, e, k, f].iter().all(|v| v.len() == n * n)
            && u.len() % n == 0
            && observe.len() % n == 0
            && !forces.is_empty()
            && forces.len() % n == 0
            && forces.iter().all(|x| x.is_finite()),
        "激励长度不符",
    )?;
    let m = u.len() / n;
    validate(laws, m)?;
    ensure(
        op.len() == 2 * m + m * m && (previous.is_empty() || previous.len() == 2 * n + m),
        "瞬态状态长度不符",
    )?;
    let base = Point {
        v: op[..m].to_vec(),
        current: op[m..2 * m].to_vec(),
        jac: op[2 * m..].to_vec(),
        excess: vec![],
    };
    let v: Vec<_> = u.chunks_exact(n).flat_map(|r| project(k, r)).collect();
    let z = transfer(u, &v, n);
    let mut x = vec![0.; n];
    let mut excess = vec![0.; m];
    let mut last = vec![0.; n];
    if !previous.is_empty() {
        x.copy_from_slice(&previous[..n]);
        excess.copy_from_slice(&previous[n..n + m]);
        last.copy_from_slice(&previous[n + m..])
    }
    let mut trace = vec![];
    let mut currents = vec![];
    let mut current = base.current.clone();
    for (step, force) in forces.chunks_exact(n).enumerate() {
        let start = previous.is_empty() && step == 0;
        if !start || norm(force) > 0. {
            let init;
            let (mut raw, correction, impedance) = if start {
                let (y, c) = initial(a, e, force, u)?;
                init = (transfer(u, &c, n), c);
                (y, &init.1, &init.0)
            } else {
                let mut rhs = force.to_vec();
                axpy(&mut rhs, &last, 1.);
                let mut y = project(f, &x);
                axpy(&mut y, &project(k, &rhs), 1.);
                for (row, &s) in v.chunks_exact(n).zip(&excess) {
                    axpy(&mut y, row, -s)
                }
                (y, &v, &z)
            };
            if m > 0 {
                let mut target = project(u, &raw);
                axpy(&mut target, &base.v, 1.);
                let mut seed = target.clone();
                axpy(&mut seed, &project(impedance, &excess), -1.);
                let point = newton(laws, &target, impedance, seed, Some(&base))?;
                current = point.current;
                excess = point.excess;
                for (row, &s) in correction.chunks_exact(n).zip(&excess) {
                    axpy(&mut raw, row, -s)
                }
            }
            x = raw
        }
        last.copy_from_slice(force);
        trace.extend(project(observe, &x));
        currents.extend_from_slice(&current)
    }
    trace.extend(currents);
    trace.extend(x);
    trace.extend(excess);
    trace.extend(last);
    checked(trace)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn initial_projection_respects_storage() {
        let (x, _) = initial(&[2., -1., -1., 1.], &[0., 0., 0., 1.], &[2., 1.], &[]).unwrap();
        assert_eq!(x, [1., 0.]);
    }
    #[test]
    fn bad_law_cannot_index_a_port() {
        assert!(validate(&[], 1).is_err());
    }
}
