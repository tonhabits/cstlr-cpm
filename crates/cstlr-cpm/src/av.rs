use crate::{Derivation, Node};
use cstlr_core::sha256::sha256_hex;

pub const SCALE_HZ: [u32; 8] = [220, 262, 294, 330, 392, 440, 523, 587];
pub const DEFAULT_RATE: u32 = 8000;
pub const DEFAULT_TOKEN_MS: u32 = 200;
const AMPLITUDE: i64 = 12000;
const SUSTAIN: i64 = 8400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AvSummary {
    pub tokens: usize,
    pub samples: usize,
    pub rate: u32,
    pub token_ms: u32,
    pub duration_ms: u32,
    pub wav_sha256: String,
}

pub fn token_freq(token: &str) -> u32 {
    let digest = sha256_hex(token.as_bytes());
    let byte = u8::from_str_radix(&digest[..2], 16).unwrap_or(0);
    SCALE_HZ[(byte as usize) % SCALE_HZ.len()]
}

fn collect_terminals(node: &Node, out: &mut Vec<String>) {
    match node {
        Node::Terminal(t) => out.push(t.clone()),
        Node::NonTerminal { children, .. } => {
            for c in children {
                collect_terminals(c, out);
            }
        }
    }
}

fn envelope(i: usize, n: usize) -> i64 {
    let a = n / 8;
    let d = n / 8;
    let r = n / 4;
    if a > 0 && i < a {
        AMPLITUDE * i as i64 / a as i64
    } else if d > 0 && i < a + d {
        AMPLITUDE - (AMPLITUDE - SUSTAIN) * (i - a) as i64 / d as i64
    } else if r > 0 && i + r >= n {
        let k = (n - 1 - i) as i64;
        SUSTAIN * k / r as i64
    } else {
        SUSTAIN
    }
}

pub fn synth_pcm(derivation: &Derivation, rate: u32, token_ms: u32) -> Result<Vec<i16>, String> {
    if rate == 0 || rate > 192_000 {
        return Err(format!("sample-rate tidak valid: {}", rate));
    }
    if token_ms == 0 || token_ms > 60_000 {
        return Err(format!("token-ms tidak valid: {}", token_ms));
    }
    let per_token = ((rate as u64) * (token_ms as u64) / 1000) as usize;
    if per_token < 8 {
        return Err("durasi token terlalu pendek (minimal 8 sampel)".to_string());
    }
    let mut tokens = Vec::new();
    collect_terminals(&derivation.tree, &mut tokens);
    let mut out = Vec::with_capacity(tokens.len() * per_token);
    for token in &tokens {
        let freq = token_freq(token) as u64;
        let half = (rate / 2) as u64;
        let mut phase: u64 = 0;
        for i in 0..per_token {
            let pos = phase % rate as u64;
            let env = envelope(i, per_token);
            let sample = if pos < half { env } else { -env };
            out.push(sample as i16);
            phase = (phase + freq) % rate as u64;
        }
    }
    Ok(out)
}

pub fn encode_wav(pcm: &[i16], rate: u32) -> Vec<u8> {
    let data_len = (pcm.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for s in pcm {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

pub fn synthesize(derivation: &Derivation, rate: u32, token_ms: u32) -> Result<(Vec<u8>, AvSummary), String> {
    let pcm = synth_pcm(derivation, rate, token_ms)?;
    let wav = encode_wav(&pcm, rate);
    let tokens = pcm.len() / (((rate as u64) * (token_ms as u64) / 1000) as usize).max(1);
    let summary = AvSummary {
        tokens,
        samples: pcm.len(),
        rate,
        token_ms,
        duration_ms: (pcm.len() as u64 * 1000 / rate as u64) as u32,
        wav_sha256: sha256_hex(&wav),
    };
    Ok((wav, summary))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameSummary {
    pub width: u32,
    pub height: u32,
    pub pixels: usize,
    pub cell: u32,
    pub noise_seed: u64,
    pub pgm_sha256: String,
}

fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn lattice(gx: i64, gy: i64, seed: u64) -> i64 {
    let key = ((gx as u64) << 32) ^ (gy as u32 as u64);
    (mix64(key ^ seed) % 256) as i64
}

pub fn value_noise(x: u32, y: u32, cell: u32, seed: u64) -> u8 {
    let cell = cell.max(1) as i64;
    let gx = (x as i64) / cell;
    let gy = (y as i64) / cell;
    let fx = (x as i64) % cell;
    let fy = (y as i64) % cell;
    let v00 = lattice(gx, gy, seed);
    let v10 = lattice(gx + 1, gy, seed);
    let v01 = lattice(gx, gy + 1, seed);
    let v11 = lattice(gx + 1, gy + 1, seed);
    let top = v00 * (cell - fx) + v10 * fx;
    let bottom = v01 * (cell - fx) + v11 * fx;
    let val = (top * (cell - fy) + bottom * fy) / (cell * cell);
    val.clamp(0, 255) as u8
}

pub fn render_frame(
    derivation: &Derivation,
    seed: u64,
    width: u32,
    height: u32,
    cell: u32,
) -> Result<(Vec<u8>, FrameSummary), String> {
    if width == 0 || height == 0 || width > 1024 || height > 1024 {
        return Err(format!("dimensi frame tidak valid: {}x{} (1..1024)", width, height));
    }
    if cell == 0 || cell > 256 {
        return Err(format!("cell tidak valid: {} (1..256)", cell));
    }
    let text_seed = u64::from_str_radix(&derivation.text_sha256[..16], 16).unwrap_or(0);
    let noise_seed = text_seed ^ seed;
    let mut pgm = Vec::with_capacity(16 + (width * height) as usize);
    pgm.extend_from_slice(format!("P5\n{} {}\n255\n", width, height).as_bytes());
    for y in 0..height {
        for x in 0..width {
            let coarse = value_noise(x, y, cell * 2, noise_seed) as i64;
            let fine = value_noise(x, y, cell, noise_seed.rotate_left(17)) as i64;
            pgm.push(((coarse * 3 + fine) / 4) as u8);
        }
    }
    let summary = FrameSummary {
        width,
        height,
        pixels: (width * height) as usize,
        cell,
        noise_seed,
        pgm_sha256: sha256_hex(&pgm),
    };
    Ok((pgm, summary))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{derive, parse_cfg};

    const GRAMMAR: &str = "HEADLINE -> TOPIK MENARIK\nTOPIK -> beras | energi\nMENARIK -> naik | stabil\n";

    #[test]
    fn token_freq_is_deterministic_and_in_scale() {
        for tok in ["beras", "energi", "naik", "stabil", "baca"] {
            let f = token_freq(tok);
            assert!(SCALE_HZ.contains(&f), "{} -> {}", tok, f);
            assert_eq!(f, token_freq(tok));
        }
        assert_eq!(token_freq("beras"), token_freq("beras"));
    }

    #[test]
    fn wav_header_and_length() {
        let g = parse_cfg(GRAMMAR).expect("parse");
        let d = derive(&g, "HEADLINE", 1, 32, 1000).expect("derive");
        let (wav, sum) = synthesize(&d, DEFAULT_RATE, DEFAULT_TOKEN_MS).expect("synth");
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[36..40], b"data");
        let data_len = u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]) as usize;
        assert_eq!(wav.len(), 44 + data_len);
        assert_eq!(sum.tokens, 2);
        assert_eq!(sum.samples, 2 * 1600);
        assert_eq!(sum.duration_ms, 400);
        assert_eq!(sum.wav_sha256, sha256_hex(&wav));
    }

    #[test]
    fn value_noise_deterministic_and_bounded() {
        for y in 0..17u32 {
            for x in 0..13u32 {
                let a = value_noise(x, y, 8, 42);
                let b = value_noise(x, y, 8, 42);
                assert_eq!(a, b);
                assert!(a <= 255);
            }
        }
        assert_ne!(value_noise(3, 3, 8, 42), value_noise(3, 3, 8, 43));
    }

    #[test]
    fn frame_pgm_header_and_hash() {
        let g = parse_cfg(GRAMMAR).expect("parse");
        let d = derive(&g, "HEADLINE", 1, 32, 1000).expect("derive");
        let (pgm, sum) = render_frame(&d, 0, 32, 16, 8).expect("frame");
        assert_eq!(&pgm[..3], b"P5\n");
        let header = b"P5\n32 16\n255\n";
        assert_eq!(&pgm[..header.len()], header);
        assert_eq!(pgm.len(), header.len() + 32 * 16);
        assert_eq!(sum.pixels, 512);
        assert_eq!(sum.pgm_sha256, sha256_hex(&pgm));
        let (pgm2, sum2) = render_frame(&d, 0, 32, 16, 8).expect("frame");
        assert_eq!(pgm, pgm2);
        assert_eq!(sum, sum2);
    }

    #[test]
    fn frame_seed_and_text_sensitive() {
        let g = parse_cfg(GRAMMAR).expect("parse");
        let d1 = derive(&g, "HEADLINE", 1, 32, 1000).expect("derive");
        let d2 = derive(&g, "HEADLINE", 2, 32, 1000).expect("derive");
        let (p1, _) = render_frame(&d1, 0, 16, 16, 8).expect("frame");
        let (p2, _) = render_frame(&d1, 1, 16, 16, 8).expect("frame");
        let (p3, _) = render_frame(&d2, 0, 16, 16, 8).expect("frame");
        assert_ne!(p1, p2);
        assert_ne!(p1, p3);
        assert!(render_frame(&d1, 0, 0, 16, 8).is_err());
        assert!(render_frame(&d1, 0, 16, 16, 0).is_err());
    }

    #[test]
    fn synth_deterministic_and_seed_sensitive() {
        let g = parse_cfg(GRAMMAR).expect("parse");
        let d1 = derive(&g, "HEADLINE", 1, 32, 1000).expect("derive");
        let d2 = derive(&g, "HEADLINE", 1, 32, 1000).expect("derive");
        let (w1, s1) = synthesize(&d1, DEFAULT_RATE, DEFAULT_TOKEN_MS).expect("synth");
        let (w2, s2) = synthesize(&d2, DEFAULT_RATE, DEFAULT_TOKEN_MS).expect("synth");
        assert_eq!(w1, w2);
        assert_eq!(s1, s2);
        let mut saw_different = false;
        for seed in 0..16u64 {
            let d = derive(&g, "HEADLINE", seed, 32, 1000).expect("derive");
            let (w, _) = synthesize(&d, DEFAULT_RATE, DEFAULT_TOKEN_MS).expect("synth");
            if w != w1 {
                saw_different = true;
                break;
            }
        }
        assert!(saw_different, "seed berbeda harus bisa menghasilkan WAV berbeda");
        assert!(synth_pcm(&d1, 0, 200).is_err());
        assert!(synth_pcm(&d1, 8000, 0).is_err());
    }
}
