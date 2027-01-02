//! Random signals, settings and cuts; the streams must keep the rules of the format.
//! CASES=100000 cargo test --release --test fuzz looks for longer, SEED= elsewhere.

use velvet::{Encoder, Mode, Settings, INPUT_RATES};

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let x = self.0 ^ self.0 >> 29;
        x.wrapping_mul(0xbf58476d1ce4e5b9) >> 20
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn unit(&mut self) -> f32 {
        self.below(1 << 24) as f32 / (1 << 24) as f32
    }
}

const KBPS: [u32; 14] = [32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];

const LSF_KBPS: [u32; 14] = [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
const LSF_RATES: [u32; 6] = [22050, 24000, 16000, 11025, 12000, 8000];

/// Pieces of very different signals, one after the other.
fn signal(r: &mut Random, len: usize) -> Vec<f32> {
    let mut x = Vec::with_capacity(len);
    while x.len() < len {
        let most = 2 << r.below(15);
        let n = (1 + r.below(most)).min(len - x.len());
        let level = [1.0, 1.0, 0.3, 0.01, 1e-4, 1e-7, 1e-30, 4.0][r.below(8)];
        let (kind, f, period) = (r.below(10), r.unit() * 3.1, 1 + r.below(3000));
        x.extend((0..n).map(|i| {
            level * match kind {
                0 => 0.0,
                1 => 1.0,
                2 => 2.0 * r.unit() - 1.0,
                3 => (i as f32 * f).sin(),
                4 => if i % period == 0 { 1.0 } else { 0.0 },
                5 => if (i / period) % 2 == 0 { 1.0 } else { -1.0 },
                6 => (i as f32 * i as f32 * 1e-5).sin(),
                7 => if r.below(50) == 0 { [f32::NAN, f32::INFINITY, -1e38, 1e-45][r.below(4)] } else { 0.1 },
                8 => (2.0 * r.unit() - 1.0) * (-((i % period) as f32) / 100.0).exp(),
                _ => (i as f32 * f).sin() * 0.5 + (i as f32 * f * 1.01).sin() * 0.5,
            }
        }));
    }
    x
}

struct Bits<'a>(&'a [u8], usize);

impl Bits<'_> {
    fn take(&mut self, n: usize) -> usize {
        let v = (0..n).fold(0, |v, i| v << 1 | (self.0[(self.1 + i) / 8] >> (7 - (self.1 + i) % 8) & 1) as usize);
        self.1 += n;
        v
    }
}

/// Reads all headers and side information.
fn check(mp3: &[u8], cbr: Option<u32>, hz: u32, channels: usize) -> usize {
    let (mut at, mut frames, mut held, mut spent) = (0, 0, 0usize, 0usize);
    while at < mp3.len() {
        let mut b = Bits(&mp3[at..], 0);
        let lsf = hz < 32000;
        let (sync, factor, rates) = match hz {
            8000..=12000 => (0xffe3, 72_000, [11025, 12000, 8000]),
            16000..=24000 => (0xfff3, 72_000, [22050, 24000, 16000]),
            _ => (0xfffb, 144_000, [44100, 48000, 32000]),
        };
        assert_eq!(b.take(16), sync);
        let kbps = (if lsf { LSF_KBPS } else { KBPS })[b.take(4) - 1];
        let rate = rates[b.take(2)];
        assert_eq!(rate, hz);
        let pad = b.take(1);
        b.take(1);
        let mode = b.take(2);
        b.take(6);
        assert_eq!(mode, if channels == 1 { 3 } else { 1 });
        assert!(cbr.is_none_or(|k| k == kbps || frames == 0));
        let size = (factor * kbps / rate) as usize + pad;
        let side = match (lsf, channels) {
            (true, 1) => 9,
            (false, 2) => 32,
            _ => 17,
        };
        let main = size - 4 - side;
        if frames > 0 {
            let begin = b.take(if lsf { 8 } else { 9 });
            if lsf {
                assert_eq!(b.take(channels), 0, "private bits");
            } else {
                assert_eq!(b.take(if channels == 1 { 5 } else { 3 }), 0, "private bits");
                assert_eq!(b.take(4 * channels), 0, "shared scalefactors");
            }
            // the data starts behind that of the frame before
            assert!(begin <= held, "{begin} bytes back, {held} there");
            assert!(held - begin >= spent.div_ceil(8), "overlap");
            let mut bits = Vec::new();
            for _ in 0..if lsf { channels } else { 2 * channels } {
                let part = b.take(12);
                let big = b.take(9);
                assert!(big <= 288);
                b.take(8);
                assert!(b.take(if lsf { 9 } else { 4 }) < 400);
                if b.take(1) == 1 {
                    let block = b.take(2);
                    assert!(block != 0);
                    assert_eq!(b.take(1), 0, "mixed block");
                    assert!((0..2).all(|_| ![4, 14].contains(&b.take(5))));
                    b.take(9);
                } else {
                    assert!((0..3).all(|_| ![4, 14].contains(&b.take(5))));
                    b.take(7);
                }
                b.take(if lsf { 2 } else { 3 });
                bits.push(part);
            }
            assert_eq!(b.1, (4 + side) * 8);
            let total: usize = bits.iter().sum();
            assert!(total.div_ceil(8) <= begin + main, "data beyond the frame");
            assert!(size + begin <= 1440 + 511, "decoder's buffer");
            // libmpg123 loses its place otherwise
            let last = bits.iter().rposition(|&n| n > 0).unwrap_or(0);
            let before: usize = bits[..last].iter().sum();
            // An empty first channel reads no bits, even for a three-byte LSF payload.
            assert!(before == 0 || (begin + main) * 8 - before >= 32, "a part ends too late: {bits:?} at {hz} Hz, {begin} + {main} bytes");
            spent = total;
            held = begin + main;
        }
        frames += 1;
        at += size;
    }
    assert_eq!(at, mp3.len());
    frames
}

#[test]
fn random_streams_keep_the_rules() {
    let env = |name: &str, or: u64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let (cases, seed) = (env("CASES", 300), env("SEED", 1));
    let next = std::sync::atomic::AtomicU64::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| loop {
                let case = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if case >= cases {
                    return;
                }
                let done = std::panic::catch_unwind(|| one(seed * 1_000_000_007 + case));
                assert!(done.is_ok(), "SEED={seed}, case {case}");
            });
        }
    });
}

fn one(seed: u64) {
    let r = &mut Random(seed.wrapping_mul(0x9e3779b97f4a7c15));
    for _ in 0..4 {
        r.next();
    }
    let rate = INPUT_RATES[r.below(INPUT_RATES.len())];
    let channels = 1 + r.below(2);
    let lsf = r.below(2) == 1;
    let rates = if lsf { LSF_KBPS } else { KBPS };
    let mode = match r.below(4) {
        0 | 1 => Mode::Cbr(rates[r.below(14)]),
        2 => Mode::Abr(rates[0] + r.below((rates[13] - rates[0] + 1) as usize) as u32),
        _ => Mode::Vbr(r.unit() * 9.99),
    };
    let output_rate = if lsf { Some(LSF_RATES[r.below(6)]) } else { [None, Some(32000), Some(44100), Some(48000)][r.below(4)] };
    let s = Settings { mode, threads: [1, 2, 5][r.below(3)], live: r.below(2) == 0, output_rate };
    let len = [0, 1, 1000, 20_000, 60_000, 200_000][r.below(6)] + r.below(2000);
    let mut pcm = vec![signal(r, len)];
    if channels == 2 {
        pcm.push(match r.below(4) {
            0 => pcm[0].clone(),
            1 => pcm[0].iter().map(|v| -v).collect(),
            2 => vec![0.0; len],
            _ => signal(r, len),
        });
    }
    let mut e = Encoder::new(rate, channels, &s).unwrap();
    let mut out = Vec::new();
    let mut at = 0;
    while at < len {
        let to = (at + 1 + r.below(50_000)).min(len);
        let part: Vec<&[f32]> = pcm.iter().map(|x| &x[at..to]).collect();
        e.push(&part, &mut out).unwrap();
        at = to;
    }
    let end = e.finish(&mut out);
    out[..end.header.len()].copy_from_slice(&end.header);
    let cbr = if let Mode::Cbr(k) = mode { Some(k) } else { None };
    assert_eq!(check(&out, cbr, e.sample_rate(), channels), end.stats.frames + 1);
}

#[test]
fn every_lsf_format_has_valid_frames_and_gapless_metadata() {
    for hz in LSF_RATES {
        for channels in 1..=2 {
            let mut r = Random(hz as u64 + channels as u64);
            let pcm: Vec<_> = (0..channels).map(|_| signal(&mut r, 7301)).collect();
            for mode in LSF_KBPS.into_iter().map(Mode::Cbr).chain([Mode::Abr(37), Mode::Vbr(0.0), Mode::Vbr(9.999)]) {
                let settings = Settings { mode, threads: 1, live: false, output_rate: Some(hz) };
                let (mp3, stats) = velvet::encode(&pcm, hz, &settings).unwrap();
                let fixed = if let Mode::Cbr(k) = mode { Some(k) } else { None };
                let count = check(&mp3, fixed, hz, channels) - 1;
                assert_eq!(count, stats.frames);
                assert_eq!(count, (7301 + velvet::DELAY + 1).div_ceil(576));
                let start = if channels == 1 { 13 } else { 21 };
                let tag = &mp3[start..];
                assert_eq!(&tag[..4], if fixed.is_some() { b"Info" } else { b"Xing" });
                assert_eq!(u32::from_be_bytes(tag[8..12].try_into().unwrap()) as usize, count);
                let ext = if tag[7] == 15 { 120 } else { 16 };
                assert_eq!(&tag[ext..ext + 9], b"LAME/VMP3");
                let mut trim = Bits(tag, (ext + 21) * 8);
                let delay = trim.take(12);
                assert_eq!(delay + 529, velvet::DELAY);
                assert_eq!(count * 576 - delay - trim.take(12), 7301);
            }
        }
    }
}

#[test]
fn lsf_streams_are_independent_of_cuts_and_threads() {
    let mut r = Random(147);
    let pcm = [signal(&mut r, 103_019), signal(&mut r, 103_019)];
    for hz in LSF_RATES {
        for mode in [Mode::Cbr(8), Mode::Cbr(160), Mode::Abr(23), Mode::Vbr(3.5)] {
            let settings = Settings { mode, threads: 1, live: true, output_rate: Some(hz) };
            let (whole, _) = velvet::encode(&pcm, 32000, &settings).unwrap();
            let mut stream = Encoder::new(32000, 2, &Settings { threads: 3, ..settings }).unwrap();
            let mut out = Vec::new();
            for (left, right) in pcm[0].chunks(1023).zip(pcm[1].chunks(1023)) {
                stream.push(&[left, right], &mut out).unwrap();
            }
            let end = stream.finish(&mut out);
            out[..end.header.len()].copy_from_slice(&end.header);
            assert!(out == whole, "{hz} {mode:?}");
        }
    }
}

#[test]
fn lsf_average_bitrates_track_the_audio_budget() {
    for hz in [8000, 11025, 24000] {
        let mut r = Random(7);
        let pcm = [signal(&mut r, 9 * hz as usize), signal(&mut r, 9 * hz as usize)];
        for k in [8, 9, 17, 31, 64, 115, 159, 160] {
            let settings = Settings { mode: Mode::Abr(k), threads: 1, live: true, output_rate: Some(hz) };
            let mut e = Encoder::new(hz, 2, &settings).unwrap();
            let mut out = Vec::new();
            e.push(&[&pcm[0], &pcm[1]], &mut out).unwrap();
            let end = e.finish(&mut out);
            let bytes = out.len() - end.header.len();
            let actual = bytes as f64 * hz as f64 / (72_000.0 * end.stats.frames as f64);
            assert!((actual - k as f64).abs() < 0.15, "{hz} {k} -> {actual}");
        }
    }
}
