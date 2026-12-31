#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KleinbergParams {
    pub lambda0: f64,
    pub lambda1: f64,
    pub gamma: f64,
    pub sigma: f64,
}

impl Default for KleinbergParams {
    fn default() -> Self {
        KleinbergParams { lambda0: 2.0, lambda1: 8.0, gamma: 1.0, sigma: 1.0 }
    }
}

fn ln_factorial(k: u64) -> f64 {
    let mut acc = 0.0;
    for i in 2..=k {
        acc += (i as f64).ln();
    }
    acc
}

pub fn emission_cost(count: u64, lambda: f64, sigma: f64) -> f64 {
    if lambda <= 0.0 {
        return if count == 0 { 0.0 } else { 1.0e12 };
    }
    let log_p = (count as f64) * lambda.ln() - lambda - ln_factorial(count);
    let cost = -log_p;
    if cost < 0.0 {
        0.0
    } else {
        sigma * cost
    }
}

pub fn kleinberg_burst(counts: &[u64], p: &KleinbergParams) -> Vec<u8> {
    let n = counts.len();
    if n == 0 {
        return Vec::new();
    }
    let e0: Vec<f64> = counts.iter().map(|&c| emission_cost(c, p.lambda0, p.sigma)).collect();
    let e1: Vec<f64> = counts.iter().map(|&c| emission_cost(c, p.lambda1, p.sigma)).collect();

    let mut cost0 = vec![0.0f64; n];
    let mut cost1 = vec![0.0f64; n];
    let mut back0 = vec![0u8; n];
    let mut back1 = vec![0u8; n];

    cost0[0] = e0[0];
    cost1[0] = e1[0] + p.gamma;
    back0[0] = 0;
    back1[0] = 0;

    for t in 1..n {
        let to0_from0 = cost0[t - 1];
        let to0_from1 = cost1[t - 1] + p.gamma;
        if to0_from0 <= to0_from1 {
            cost0[t] = to0_from0 + e0[t];
            back0[t] = 0;
        } else {
            cost0[t] = to0_from1 + e0[t];
            back0[t] = 1;
        }
        let to1_from0 = cost0[t - 1] + p.gamma;
        let to1_from1 = cost1[t - 1];
        if to1_from0 < to1_from1 {
            cost1[t] = to1_from0 + e1[t];
            back1[t] = 0;
        } else {
            cost1[t] = to1_from1 + e1[t];
            back1[t] = 1;
        }
    }

    let mut state = if cost0[n - 1] <= cost1[n - 1] { 0u8 } else { 1u8 };
    let mut levels = vec![0u8; n];
    for t in (0..n).rev() {
        levels[t] = state;
        if t > 0 {
            state = if state == 0 { back0[t] } else { back1[t] };
        }
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_series_has_no_burst() {
        let counts = vec![2u64; 24];
        let levels = kleinberg_burst(&counts, &KleinbergParams::default());
        assert_eq!(levels.len(), 24);
        assert!(levels.iter().all(|&l| l == 0));
    }

    #[test]
    fn spike_series_detects_burst_region() {
        let mut counts = vec![1u64; 20];
        counts.extend(vec![9u64; 10]);
        counts.extend(vec![1u64; 20]);
        let levels = kleinberg_burst(&counts, &KleinbergParams::default());
        assert_eq!(levels.len(), 50);
        let burst_count: usize = levels.iter().map(|&l| l as usize).sum();
        assert!(burst_count >= 6 && burst_count <= 16, "burst_count={}", burst_count);
        assert!(levels[22..28].iter().all(|&l| l == 1));
        assert_eq!(levels[0], 0);
        assert_eq!(levels[49], 0);
    }

    #[test]
    fn empty_and_single() {
        assert!(kleinberg_burst(&[], &KleinbergParams::default()).is_empty());
        assert_eq!(kleinberg_burst(&[9], &KleinbergParams::default()), vec![1]);
        assert_eq!(kleinberg_burst(&[0], &KleinbergParams::default()), vec![0]);
    }

    #[test]
    fn deterministic_repeat() {
        let counts = vec![0, 1, 2, 1, 0, 8, 9, 7, 2, 1, 0, 0, 6, 8, 1];
        let p = KleinbergParams::default();
        assert_eq!(kleinberg_burst(&counts, &p), kleinberg_burst(&counts, &p));
    }
}
