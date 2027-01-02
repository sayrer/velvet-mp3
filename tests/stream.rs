use velvet::{encode, Encoder, Error, Mode, Settings};

fn music(samples: usize, channels: usize) -> Vec<Vec<f32>> {
    let mut seed = 1u32;
    (0..channels)
        .map(|ch| {
            (0..samples)
                .map(|i| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let noise = (seed >> 16) as f32 / 32768.0 - 1.0;
                    let t = i as f32;
                    let hit = (-((i % 11025) as f32) / 900.0).exp();
                    0.3 * (t * 0.031).sin() + 0.1 * (t * (0.11 + 0.01 * ch as f32)).sin() + 0.3 * hit * noise
                })
                .collect()
        })
        .collect()
}

const MODES: [Mode; 5] = [Mode::Cbr(48), Mode::Cbr(160), Mode::Abr(96), Mode::Vbr(0.0), Mode::Vbr(6.0)];

/// Offsets and header fields of all frames; panics where one does not follow the other.
fn frames(mp3: &[u8]) -> Vec<(usize, usize)> {
    const KBPS: [usize; 15] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
    let mut out = Vec::new();
    let mut at = 0;
    while at < mp3.len() {
        assert_eq!((mp3[at], mp3[at + 1]), (0xff, 0xfb), "no frame at {at}");
        let rate = [44100, 48000, 32000][(mp3[at + 2] >> 2 & 3) as usize];
        let size = 144_000 * KBPS[(mp3[at + 2] >> 4) as usize] / rate + (mp3[at + 2] >> 1 & 1) as usize;
        out.push((at, size));
        at += size;
    }
    assert_eq!(at, mp3.len());
    out
}

#[test]
fn how_the_input_is_cut_does_not_matter() {
    let pcm = music(400_000, 2);
    for mode in MODES {
        for live in [false, true] {
            let s = Settings { mode, threads: 2, live, output_rate: None };
            let (whole, _) = encode(&pcm, 44100, &s).unwrap();
            let mut e = Encoder::new(44100, 2, &s).unwrap();
            let mut out = Vec::new();
            let (mut at, mut n) = (0, 1);
            while at < 400_000 {
                let to = (at + n).min(400_000);
                let flat: Vec<f32> = (at..to).flat_map(|i| [pcm[0][i], pcm[1][i]]).collect();
                if n % 2 == 0 {
                    e.push_interleaved(&flat, &mut out).unwrap();
                } else {
                    e.push(&[&pcm[0][at..to], &pcm[1][at..to]], &mut out).unwrap();
                }
                at = to;
                n = n * 7 % 50_021;
            }
            let end = e.finish(&mut out);
            out[..end.header.len()].copy_from_slice(&end.header);
            assert!(out == whole, "{mode:?} live {live}");
        }
    }
}

#[test]
fn the_number_of_threads_does_not_matter() {
    let pcm = music(150_000, 2);
    for mode in MODES {
        let one = encode(&pcm, 48000, &Settings { mode, threads: 1, live: false, output_rate: None }).unwrap().0;
        let many = encode(&pcm, 48000, &Settings { mode, threads: 7, live: false, output_rate: None }).unwrap().0;
        assert!(one == many, "{mode:?}");
    }
}

#[test]
fn any_length_gives_whole_frames_that_cover_it() {
    for samples in [0, 1, 2, 575, 576, 1151, 1152, 1153, 5000] {
        for channels in [1, 2] {
            for mode in MODES {
                let (mp3, stats) = encode(&music(samples, channels), 32000, &Settings { mode, threads: 1, live: false, output_rate: None }).unwrap();
                let f = frames(&mp3);
                assert_eq!(f.len(), stats.frames + 1);
                assert!(stats.frames * 1152 > samples + velvet::DELAY);
                assert!((stats.frames - 1) * 1152 <= samples + velvet::DELAY + 1);
            }
        }
    }
}

#[test]
fn a_live_stream_comes_out_soon() {
    let pcm = music(44100 * 4, 1);
    let mut e = Encoder::new(44100, 1, &Settings { mode: Mode::Cbr(64), threads: 1, live: true, output_rate: None }).unwrap();
    let mut out = Vec::new();
    e.push(&[&pcm[0]], &mut out).unwrap();
    let seconds = (frames(&out[..out.len()]).len() - 1) as f32 * 1152.0 / 44100.0;
    assert!(seconds > 2.5, "{seconds}");
}

#[test]
fn average_bitrates_are_met() {
    // At 32 kHz the largest frames leave no reservoir, and what they do not use is stuffing; at 32 kbps there is
    // no smaller frame to make up for a larger one.
    for (rate, channels, rates) in [(44100, 2, [32, 64, 100, 128, 192]), (32000, 2, [40, 96, 128, 192, 250]), (48000, 1, [32, 48, 80, 128, 192])] {
        let pcm = music(rate as usize * 20, channels);
        for kbps in rates {
            for live in [false, true] {
                let (_, stats) = encode(&pcm, rate, &Settings { mode: Mode::Abr(kbps), threads: 4, live, output_rate: None }).unwrap();
                assert!((stats.kbps / kbps as f64 - 1.0).abs() < 0.02, "{rate} Hz, {kbps} kbps, live {live}: {}", stats.kbps);
            }
        }
    }
}

#[test]
fn silence_does_not_pay_for_a_burst() {
    // Digital silence takes the smallest frames. What that saves used to go to the sound behind it: 304 kbps for
    // half a minute at a target of 128 after a minute of silence, and 149 kbps for the whole file.
    let (silence, sound) = (40 * 44100, 30 * 44100);
    let alone = music(sound, 2);
    let pcm: Vec<Vec<f32>> = alone.iter().map(|x| [&vec![0.0; silence][..], &x[..]].concat()).collect();
    for (kbps, live) in [(128, false), (128, true), (48, true), (224, false)] {
        let s = Settings { mode: Mode::Abr(kbps), threads: 4, live, output_rate: None };
        let (mp3, stats) = encode(&pcm, 44100, &s).unwrap();
        let frames = frames(&mp3);
        // from the frame that the sound starts in, and the first five seconds of that
        let first = 1 + (silence + velvet::DELAY) / 1152;
        let rate = |f: &[(usize, usize)]| f.iter().map(|f| f.1).sum::<usize>() as f64 * 8.0 * 44.1 / 1152.0 / f.len() as f64;
        let (all, start, before) = (rate(&frames[first..]), rate(&frames[first..first + 190]), rate(&frames[1..first - 1]));
        assert!(before < 32.0, "{kbps} kbps: {before} in silence");
        assert!(stats.kbps < kbps as f64, "{kbps} kbps: {} for all", stats.kbps);
        assert!(all > 0.98 * kbps as f64 && all < 1.1 * kbps as f64, "{kbps} kbps: {all} after silence");
        assert!(start < 1.15 * kbps as f64, "{kbps} kbps: {start} at first");
        // close to the sound alone
        let (_, stats) = encode(&alone, 44100, &s).unwrap();
        assert!((all / stats.kbps - 1.0).abs() < 0.1, "{kbps} kbps: {all} after silence, {} alone", stats.kbps);
    }
}

#[test]
fn every_input_rate_works() {
    for rate in velvet::INPUT_RATES {
        for (kbps, channels) in [(320, 2), (48, 1)] {
            let pcm = music(rate as usize, channels);
            let s = Settings { mode: Mode::Cbr(kbps), threads: 1, live: false, output_rate: None };
            let e = Encoder::new(rate, channels, &s).unwrap();
            let out = e.sample_rate();
            assert!(![32000, 44100, 48000].contains(&rate) || out == rate);
            let (_, stats) = encode(&pcm, rate, &s).unwrap();
            assert_eq!(stats.frames, (out as usize + velvet::DELAY + 1).div_ceil(1152));
        }
        let kept = Settings { mode: Mode::Cbr(32), threads: 1, live: false, output_rate: Some(48000) };
        assert_eq!(Encoder::new(rate, 1, &kept).unwrap().sample_rate(), 48000);
    }
}

#[test]
fn bad_settings_are_refused() {
    let new = |rate, channels, mode| Encoder::new(rate, channels, &Settings { mode, threads: 1, live: false, output_rate: None }).err();
    assert_eq!(new(22051, 2, Mode::Cbr(128)), Some(Error::SampleRate));
    assert_eq!(new(44100, 3, Mode::Cbr(128)), Some(Error::Channels));
    assert_eq!(new(44100, 0, Mode::Cbr(128)), Some(Error::Channels));
    assert_eq!(new(44100, 2, Mode::Cbr(100)), Some(Error::Bitrate));
    assert_eq!(new(44100, 2, Mode::Abr(321)), Some(Error::Bitrate));
    assert_eq!(new(44100, 2, Mode::Vbr(f32::NAN)), Some(Error::Quality));
    assert_eq!(new(44100, 2, Mode::Vbr(10.0)), Some(Error::Quality));
    let s = Settings { output_rate: Some(22051), ..Default::default() };
    assert_eq!(Encoder::new(44100, 2, &s).err(), Some(Error::SampleRate));
    let mut e = Encoder::new(44100, 2, &Settings::default()).unwrap();
    assert_eq!(e.push(&[&[0.0]], &mut Vec::new()), Err(Error::Channels));
    assert_eq!(e.push(&[&[0.0], &[]], &mut Vec::new()), Err(Error::Channels));
    assert_eq!(e.push_interleaved(&[0.0; 3], &mut Vec::new()), Err(Error::Channels));
}

#[test]
fn a_finished_stream_takes_no_more() {
    let pcm = music(60_000, 2);
    for (rate, mode) in [(44100, Mode::Cbr(128)), (8000, Mode::Vbr(4.0)), (96000, Mode::Abr(80))] {
        let mut e = Encoder::new(rate, 2, &Settings { mode, threads: 2, live: true, output_rate: None }).unwrap();
        let mut out = Vec::new();
        e.push(&[&pcm[0], &pcm[1]], &mut out).unwrap();
        let end = e.finish(&mut out);
        let size = out.len();
        assert_eq!(e.push(&[&pcm[0], &pcm[1]], &mut out), Err(Error::Finished));
        assert_eq!(e.push(&[&[], &[]], &mut out), Err(Error::Finished));
        assert_eq!(e.push_interleaved(&pcm[0], &mut out), Err(Error::Finished));
        // the second end is the first again
        let again = e.finish(&mut out);
        assert_eq!(out.len(), size);
        assert_eq!(again.header, end.header);
        assert_eq!((again.stats.frames, again.stats.kbps), (end.stats.frames, end.stats.kbps));
        assert_eq!(frames(&out).len(), end.stats.frames + 1);
    }
}

#[test]
fn sustained_noise_does_not_get_empty_frames_at_32_kbps() {
    // With very little room per frame, even the estimated cost of coding
    // zeros in every band can exceed the budget. The actual codes still fit.
    let mut seed = 79u32;
    let pcm: Vec<Vec<_>> = (0..2)
        .map(|_| {
            (0..48000 * 4)
                .map(|_| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    (seed >> 16) as f32 / 65536.0 - 0.5
                })
                .collect()
        })
        .collect();
    let (mp3, _) = encode(&pcm, 48000, &Settings { mode: Mode::Cbr(32), ..Default::default() }).unwrap();
    let frames = frames(&mp3);
    for &(at, _) in &frames[3..frames.len() - 2] {
        // Stereo side information starts with 20 bits followed by four
        // 59-bit records. Each starts with a 12-bit part2_3_length.
        let side = &mp3[at + 4..at + 36];
        let used = (0..4).any(|i| {
            let start = 20 + 59 * i;
            (start..start + 12).any(|b| side[b / 8] & (128 >> (b % 8)) != 0)
        });
        assert!(used, "empty frame at byte {at}");
    }
}

#[test]
fn output_rate_selects_the_layer_three_bitrate_table() {
    let rate = |mode, output_rate| {
        Encoder::new(44100, 2, &Settings { mode, output_rate, ..Default::default() }).map(|e| e.sample_rate())
    };
    for input in [8000, 16000, 22050, 24000, 44100, 48000] {
        let s = Settings { mode: Mode::Cbr(8), ..Default::default() };
        assert_eq!(Encoder::new(input, 2, &s).unwrap().sample_rate(), 8000);
    }
    assert_eq!(rate(Mode::Cbr(24), None), Ok(22050));
    assert_eq!(rate(Mode::Cbr(144), None), Ok(22050));
    assert_eq!(rate(Mode::Abr(144), None), Ok(44100));
    assert_eq!(rate(Mode::Abr(15), None), Ok(8000));
    assert_eq!(rate(Mode::Cbr(8), Some(24000)), Ok(24000));
    for k in [8, 16, 24, 144] {
        assert_eq!(rate(Mode::Cbr(k), Some(32000)), Err(Error::Bitrate));
    }
    for mode in [Mode::Cbr(12), Mode::Cbr(192), Mode::Abr(7), Mode::Abr(161)] {
        assert_eq!(rate(mode, Some(16000)), Err(Error::Bitrate));
    }
}
