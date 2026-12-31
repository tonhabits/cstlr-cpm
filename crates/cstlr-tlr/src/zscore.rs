use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct SourceCount {
    pub source: String,
    pub count: f64,
    pub total: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceZ {
    pub source: String,
    pub rate: f64,
    pub z: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ZResult {
    pub sources: Vec<SourceZ>,
    pub mean: f64,
    pub std: f64,
    pub max_z: f64,
    pub above: Vec<String>,
}

pub fn zscore_sources(samples: &[SourceCount], z_min: f64) -> Result<ZResult, String> {
    if samples.is_empty() {
        return Err("tidak ada sampel sumber".to_string());
    }
    let mut seen = BTreeMap::new();
    for s in samples {
        if s.source.trim().is_empty() {
            return Err("nama sumber kosong".to_string());
        }
        if !s.count.is_finite() || !s.total.is_finite() || s.count < 0.0 || s.total <= 0.0 {
            return Err(format!("nilai tidak valid untuk sumber {}: count={} total={}", s.source, s.count, s.total));
        }
        if s.count > s.total {
            return Err(format!("count > total untuk sumber {}", s.source));
        }
        if seen.insert(s.source.clone(), true).is_some() {
            return Err(format!("sumber duplikat dalam satu jendela: {}", s.source));
        }
    }
    let mut rates: Vec<(String, f64)> = samples
        .iter()
        .map(|s| (s.source.clone(), s.count / s.total))
        .collect();
    rates.sort_by(|a, b| a.0.cmp(&b.0));
    let n = rates.len() as f64;
    let mean = rates.iter().map(|(_, r)| *r).sum::<f64>() / n;
    let variance = rates.iter().map(|(_, r)| (r - mean) * (r - mean)).sum::<f64>() / n;
    let std = variance.sqrt();
    let mut sources = Vec::with_capacity(rates.len());
    for (source, rate) in rates {
        let z = if std > 0.0 { (rate - mean) / std } else { 0.0 };
        sources.push(SourceZ { source, rate, z });
    }
    let above: Vec<String> = sources.iter().filter(|s| s.z >= z_min).map(|s| s.source.clone()).collect();
    let max_z = sources.iter().map(|s| s.z).fold(f64::NEG_INFINITY, f64::max);
    Ok(ZResult {
        sources,
        mean,
        std,
        max_z: if max_z.is_finite() { max_z } else { 0.0 },
        above,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sc(source: &str, count: f64, total: f64) -> SourceCount {
        SourceCount { source: source.to_string(), count, total }
    }

    #[test]
    fn population_zscore() {
        let res = zscore_sources(&[sc("a", 1.0, 10.0), sc("b", 2.0, 10.0), sc("c", 9.0, 10.0)], 1.0).unwrap();
        assert!((res.mean - 0.4).abs() < 1e-12);
        assert!((res.std - (0.12666666666666665f64).sqrt()).abs() < 1e-12);
        assert_eq!(res.sources.len(), 3);
        let c = res.sources.iter().find(|s| s.source == "c").unwrap();
        assert!((c.z - (0.5 / res.std)).abs() < 1e-12);
        assert!(c.z >= 1.0);
        assert_eq!(res.above, vec!["c".to_string()]);
        assert!((res.max_z - c.z).abs() < 1e-12);
    }

    #[test]
    fn zero_variance_and_threshold() {
        let res = zscore_sources(&[sc("a", 5.0, 10.0), sc("b", 5.0, 10.0)], 1.0).unwrap();
        assert_eq!(res.std, 0.0);
        assert!(res.sources.iter().all(|s| s.z == 0.0));
        assert!(res.above.is_empty());
        let res = zscore_sources(&[sc("a", 1.0, 10.0), sc("b", 9.0, 10.0)], 0.5).unwrap();
        assert_eq!(res.above, vec!["b".to_string()]);
    }

    #[test]
    fn rejects_duplicate_source() {
        assert!(zscore_sources(&[sc("a", 1.0, 10.0), sc("a", 2.0, 10.0)], 1.0).is_err());
        assert!(zscore_sources(&[], 1.0).is_err());
        assert!(zscore_sources(&[sc("a", 11.0, 10.0)], 1.0).is_err());
    }
}
