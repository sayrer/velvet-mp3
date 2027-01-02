//! Pin each search and acceleration path separately. The signal is made of integers, so that it is the same as well.
//! After a change that is meant to alter the output, run with `--nocapture` and copy the new sums.

use velvet::{encode, Mode, Settings};

fn signal(samples: usize, channels: usize) -> Vec<Vec<f32>> {
    let mut seed = 1u32;
    // tones from a recursion with rounded integers: y = c * y1 - y2
    let mut tones = [(2_145_386_496i64, 0i64, 40_000_000i64), (2_131_000_000, 0, 90_000_000), (1_900_000_000, 0, 200_000_000)];
    let mut out = vec![Vec::with_capacity(samples); channels];
    for i in 0..samples {
        let mut sum = 0;
        for (c, y2, y1) in &mut tones {
            let y = ((*c * *y1) >> 30) - *y2;
            (*y2, *y1) = (*y1, y.clamp(-(1 << 40), 1 << 40));
            sum += y >> 15;
        }
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = (seed >> 16) as i64 - 32768;
        let burst = noise * (9000 - i as i64 % 9000).pow(2) / (9000 * 9000);
        for (ch, out) in out.iter_mut().enumerate() {
            let quiet = (i / 30_000 % 3 == 2) as i64 * 6;
            out.push((((sum * (3 + ch as i64) / 4 + burst) >> quiet) as f32 / 65536.0).clamp(-1.0, 1.0));
        }
    }
    out
}

#[test]
fn output_is_the_same_everywhere() {
    #[cfg(all(feature = "apple", target_vendor = "apple"))]
    let cases = [
        (44100, 2, Mode::Cbr(128), 0xad3748a0dfc3f119),
        (44100, 2, Mode::Cbr(48), 0x5aecc7005aec342d),
        (48000, 1, Mode::Cbr(64), 0x9c4cd54dccbbb876),
        (96000, 2, Mode::Cbr(320), 0xe3a21e844c1c8a3e),
        (32000, 2, Mode::Abr(100), 0x191771fe4f066dca),
        (44100, 2, Mode::Vbr(0.0), 0x2aac96dc178b5ed1),
        (44100, 2, Mode::Vbr(0.213), 0xef03027aac922fbc),
        (48000, 2, Mode::Vbr(1.0), 0xcc3e4fc754ff372c),
        (48000, 1, Mode::Vbr(5.0), 0x53f7c86714528b11),
    ];
    #[cfg(not(all(feature = "apple", target_vendor = "apple")))]
    let cases = [
        (44100, 2, Mode::Cbr(128), 0x68eef4b14a185108),
        (44100, 2, Mode::Cbr(48), 0x057213db82690864),
        (48000, 1, Mode::Cbr(64), 0x0d3c78ab68894fae),
        (96000, 2, Mode::Cbr(320), 0xee471acbec919e67),
        (32000, 2, Mode::Abr(100), 0x53fecaa0fe661586),
        (44100, 2, Mode::Vbr(0.0), 0xd421413b49231fea),
        (44100, 2, Mode::Vbr(0.213), 0x40524dc821493563),
        (48000, 2, Mode::Vbr(1.0), 0x64a6d37c17daefe6),
        (48000, 1, Mode::Vbr(5.0), 0x72bc3fed9cbe7795),
    ];
    let mut wrong = 0;
    for (rate, channels, mode, sum) in cases {
        let s = Settings { mode, ..Default::default() };
        let mp3 = encode(&signal(150_000, channels), rate, &s).unwrap().0;
        // FNV-1a
        let is = mp3.iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3));
        println!("{rate} {channels} {mode:?} {is:#018x}");
        wrong += (is != sum) as u32;
    }
    assert_eq!(wrong, 0);
}

#[test]
fn lower_rates_are_the_same_everywhere() {
    #[cfg(all(feature = "apple", target_vendor = "apple"))]
    let cases = [
        (24000, 2, Mode::Cbr(64), 0xa9696f2f1bf950c2),
        (22050, 1, Mode::Cbr(32), 0x4a7d3e79fdaed537),
        (16000, 2, Mode::Vbr(4.0), 0x921dee7170ab29bb),
        (12000, 2, Mode::Abr(40), 0x4a1f27438218dfaf),
        (11025, 1, Mode::Cbr(16), 0xa43b74bc645f1390),
        (8000, 1, Mode::Vbr(7.0), 0x191ea060971bfb01),
    ];
    #[cfg(not(all(feature = "apple", target_vendor = "apple")))]
    let cases = [
        (24000, 2, Mode::Cbr(64), 0x14a54f2aaac63169),
        (22050, 1, Mode::Cbr(32), 0xc20a57e5eeef55b5),
        (16000, 2, Mode::Vbr(4.0), 0xdf69cd58fe7785d7),
        (12000, 2, Mode::Abr(40), 0xcbf0237ffb69351e),
        (11025, 1, Mode::Cbr(16), 0xfa354aea1921a51a),
        (8000, 1, Mode::Vbr(7.0), 0x5684e038ca1af359),
    ];
    let mut wrong = 0;
    for (rate, channels, mode, sum) in cases {
        let s = Settings { mode, output_rate: Some(rate), ..Default::default() };
        let mp3 = encode(&signal(100_000, channels), rate, &s).unwrap().0;
        let is = mp3.iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3));
        println!("{rate} {channels} {mode:?} {is:#018x}");
        wrong += (is != sum) as u32;
    }
    assert_eq!(wrong, 0);
}
