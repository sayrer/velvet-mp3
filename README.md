# Velvet MP3

A fast, high-quality, public-domain MP3 encoder that matches or outperforms all other known MP3 encoders in quality and speed, especially sound quality at lower bitrates.

- __Try it:__ [Browser encoder](https://marcoarment.github.io/velvet-mp3/encoder/) · [Blind listening test](https://marcoarment.github.io/velvet-mp3-comparisons/)
- Interactive graphs: [CBR](https://marcoarment.github.io/velvet-mp3/VELVET-COMPARISON.html#cbr) · [VBR](https://marcoarment.github.io/velvet-mp3/VELVET-COMPARISON.html#music)

Highlights:

- Matches or beats [FLAME](https://github.com/marcoarment/flame) and LAME's highest-quality modes (including `V0` VBR) in both speed and quality
- Written entirely in safe Rust, and doesn't require the Rust standard library
- C interface and Swift package for easy integration into any project or platform
- Zero dependencies
- Public-domain license with no requirements or restrictions

Velvet MP3 is entirely AI-coded using flagship models. Marco provides funding, direction, hardware, libraries of music and podcasts for testing and training, listening tests, and ideas, some of which are good (and many of which aren't).

Please note: if you wish to contribute pull requests, everything in the above list is a firm requirement. But you can do whatever you want in your own fork — it's public-domain!

## Install

On a Mac or Linux with [Homebrew](https://brew.sh):

```sh
brew install marcoarment/tap/velvetmp3
```

Without Homebrew, download the tool itself. It needs nothing else installed. Replace `macos` with `linux-x86_64` or `linux-arm64`:

```sh
curl -L https://github.com/marcoarment/velvet-mp3/releases/latest/download/velvetmp3-macos.tar.gz | tar xz
velvetmp3/bin/velvetmp3 in.wav
```

For Windows, get [the zip file](https://github.com/marcoarment/velvet-mp3/releases/latest/download/velvetmp3-windows-x86_64.zip).
All of these include the [C library](#c). For an app, add the [Swift package](#swift). Or just [try it in the browser](https://marcoarment.github.io/velvet-mp3/encoder/).

To build it yourself you need only [Rust](https://rustup.rs) 1.82 or later: `cargo install velvetmp3`.

## Command line

```
velvetmp3 in.wav                   # in.mp3 with VBR quality 2, about 175 kbps for music in stereo
velvetmp3 -V 0 in.wav out.mp3      # best VBR quality, about 230 kbps
velvetmp3 -b 128 in.wav out.mp3    # constant bitrate
velvetmp3 -m -r 24000 -b 32 talk.wav speech.mp3   # MPEG-2 mono
velvetmp3 -m -r 8000 -b 8 talk.wav small.mp3      # MPEG-2.5 mono
velvetmp3 -b 64 -m --title "Episode 1" --cover art.jpg --chapters chapters.txt talk.wav
velvetmp3 -a 160 in.flac out.mp3   # average bitrate; reads WAV, AIFF and FLAC
velvetmp3 -V 4 -o mp3s *.flac      # many files at once
ffmpeg -i in.m4a -f wav - | velvetmp3 - out.mp3
```

`velvetmp3 --help` lists the options.

### MP3 output formats

Choose the sample rate with `-r` in Hz. Velvet selects the corresponding Layer III version and resamples the input when needed.
All nine rates support mono and stereo, constant bitrate (`-b`), average bitrate (`-a`) and variable bitrate (`-V`).

| Version | Output rates (Hz) | CBR settings (kbps) | ABR range (kbps) |
|---|---|---|---|
| MPEG-1 | 32000, 44100, 48000 | 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320 | 32–320 |
| MPEG-2 | 16000, 22050, 24000 | 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160 | 8–160 |
| MPEG-2.5 | 8000, 11025, 12000 | Same as MPEG-2 | 8–160 |

Automatic selection keeps the existing MPEG-1 behavior, including for low-rate input, unless you request CBR at 8, 16, 24 or 144 kbps or ABR below 32 kbps. Below 16 kbps it chooses 8 kHz. Set `-r` explicitly to choose a particular rate. In Rust and C use `output_rate`, in Swift and JavaScript use `outputRate`. The browser encoder has an **Output rate** menu.

For speech at very low bitrates, try mono and a lower sample rate. At 8 kbps and 24 kHz, stereo frame headers and side information leave just three bytes per frame for audio. Some players have limited MPEG-2.5 support. Lower rates have their own [results](#lower-sample-rates); the other quality and speed results cover MPEG-1.

## Rust

Run `cargo add velvetmp3`. Import the library as `velvet`.
With `default-features = false` it is `no_std`: it needs only `alloc`, and uses one thread.

```rust
let settings = velvet::Settings { mode: velvet::Mode::Cbr(128), ..Default::default() };
let mut encoder = velvet::Encoder::new(44100, 2, &settings)?;
let mut mp3 = Vec::new();
encoder.push_interleaved(&samples, &mut mp3)?;       // f32 with a full scale of 1; as often as needed
let end = encoder.finish(&mut mp3);
mp3[..end.header.len()].copy_from_slice(&end.header); // length, seek points, what to cut for gapless playback
```

## C

The [downloads](#install) contain `velvetmp3.h` and static and dynamic versions of `libvelvetmp3`. With Homebrew:

```sh
cc app.c $(pkg-config --cflags --libs velvetmp3)
```

To build the libraries yourself, run `cargo build --release` in `capi`.
See the example in [`capi/include/velvetmp3.h`](capi/include/velvetmp3.h). Each push replaces the output.
A rejected push clears it. After `velvet_finish`, the last output and the header stay readable until `velvet_free`.

## Swift

In Xcode, choose File → Add Package Dependencies and paste `https://github.com/marcoarment/velvet-mp3`. Or in `Package.swift`:

```swift
.package(url: "https://github.com/marcoarment/velvet-mp3", from: "0.1.2")     // the product is "VelvetMP3"
```

For macOS 12 and iOS 15 or later, and the simulator. The encoder comes compiled, so Rust is not needed.

```swift
import VelvetMP3

var tag = VelvetTag()
tag.title = "Episode 1"
tag.chapters = [.init(start: 0, title: "Intro"), .init(start: 62.5, title: "News")]
try VelvetFileWriter.convert(wavURL, to: mp3URL, mode: .constant(kbps: 96), tag: tag)
```

`convert` reads what the system can read, with one or two channels and a sample rate that the encoder takes (the usual ones from
8 to 192 kHz). It writes beside the destination and moves the file there at the end, so a failure leaves nothing behind and an
older file whole. `VelvetEncoder` takes samples or `AVAudioPCMBuffer`s of `Float32` or `Int16` and returns `Data`.

## Browser

[Encode a file in your browser](https://marcoarment.github.io/velvet-mp3/encoder/) or [compare Velvet MP3 with LAME and optional Opus](https://marcoarment.github.io/velvet-mp3-comparisons/). Your audio stays on your device.

Choose or drop a WAV, FLAC, AIFF, MP3, M4A or MP4 file. The same formats work when adding another encoder’s file for comparison.
The page reads PCM WAV directly to preserve its sample rate. It tries Web Audio for other files, with a local WebAssembly fallback for MP3
and for AAC-LC and Apple Lossless (ALAC) audio in M4A and MP4, including video files. Other formats such as raw AAC, Ogg, Opus and WebM
depend on browser support. Use unprotected files.

Run these commands from the project root to build and test the standalone page.

```sh
(cd capi && cargo build --release --target wasm32-unknown-unknown)
wasm=capi/target/wasm32-unknown-unknown/release/velvetmp3.wasm
node web/build.mjs "$wasm" web/velvetmp3.html
node web/check.mjs "$wasm"
```

Open `web/velvetmp3.html` to encode files, compare audio and run blind tests without a server.
To embed the encoder, import `load` from [`web/velvetmp3.js`](web/velvetmp3.js) and call
`const velvet = await load(wasmBytes)`. Use `velvet.encode` for a whole file. For streaming, create a
`velvet.Encoder`, push one `Float32Array` per channel at a time and end with `finish()` or `free()`.

## Implementation details

- Velvet scores above LAME at every tested CBR bitrate in the [listener model](#listener-model-results)
  when both keep the input sample rate. A blind test with one listener found a bug that the model missed.
- All [indexed Layer III rates](#mp3-output-formats) from 8 to 48 kHz. Input rates from 8 to 192 kHz.
- Gapless playback, exact seeking, ID3 tags with cover and chapters.
- Uses all processor cores. The output is the same on every platform and for any number of threads.
- Safe Rust without dependencies; `unsafe` only at the C boundary.
- For Rust, C, Swift, browsers, and the command line.

The encoder targets 64-bit processors and has its own API.

### Choices it makes for you

- In MPEG-1, CBR and ABR keep a sample rate of 32, 44.1 or 48 kHz, and treble up to 14 kHz at 32 kbps in stereo, 18.5 at 64 and
  20 at 96. Below about 80 kbps, `-r 32000` trades treble for fewer artifacts. VBR of low quality does that by itself.
- Input beyond full scale is clipped.
- The encoder name in the file is `LAME/VMP3`. No code or derivative of LAME is actually involved in Velvet MP3, but many decoders only 
  support gapless playback when this string begins with `LAME`. When available, the encoded frames' unused space also includes `Velvet MP3`.

## Quality

The [interactive comparison](https://marcoarment.github.io/velvet-mp3/VELVET-COMPARISON.html#cbr) lets you switch metrics, filter by clip type and
inspect individual encodes. For offline use, save the [standalone HTML file](VELVET-COMPARISON.html).
The [method and results](benchmarks/README.md) cover 3,264 encodes of 56 clips. All scores are predictions.

### Constant bitrate

We encoded the same eight speech clips, eight music clips and eight clips of speech over music at each rate.
All three MP3 encoders kept the input sample rate. Apple HE-AAC runs through 80 kbps. Opus (VBR) uses the same
target rates, but its actual bitrate varies with the audio.

At **64 kbps**, Velvet scored about as well as LAME at **91 kbps** across four measures. The first graph
estimates that equivalent bitrate for each encoder. Higher is better. The estimate stops at 320 kbps,
the highest LAME rate tested.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="benchmarks/cbr-dark.svg">
  <img src="benchmarks/cbr-light.svg" alt="LAME-equivalent bitrate for Velvet MP3, LAME, FLAME, HE-AAC and Opus (VBR) at targets from 32 to 320 kbps.">
</picture>

The four measures sometimes disagree. At 64 kbps, Velvet outscored FLAME on ViSQOL, spectral error and
magnitude noise-to-mask ratio (NMR). FLAME had the lower CDPAM distance. Arrows show which direction is better.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="benchmarks/cbr-metrics-dark.svg">
  <img src="benchmarks/cbr-metrics-light.svg" alt="ViSQOL, CDPAM, spectral error and magnitude NMR by target bitrate on the 24 balanced clips.">
</picture>

### High-quality music

The [music comparison](https://marcoarment.github.io/velvet-mp3/VELVET-COMPARISON.html#music) uses 32 separate stereo excerpts. The graphs below
show encodes averaging at least 160 kbps. The vertical line marks **LAME V0 at 248.7 kbps**.
Velvet V0 averaged 255.8 kbps, so we also tested Velvet V0.213 and Opus at a target of 248.004 kbps
to match LAME V0’s total file size.

At that size, Velvet led LAME on all five averages. Velvet had the lowest mean CDPAM and Zimtohrli
distances, spectral error and magnitude NMR among the three encoders. Opus had the highest mean ViSQOL.
Only listening tests can tell us which differences are audible.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="benchmarks/music-high-dark.svg">
  <img src="benchmarks/music-high-light.svg" alt="Four quality measures for Velvet MP3, LAME and Opus at high VBR rates, with a reference line at LAME V0.">
</picture>

### Quality per byte

Across the full VBR range, the left graph shows predicted quality and the right shows **ViSQOL points
above 1 per MB**. We divide the mean score above the scale minimum by the mean file size in decimal
megabytes, including headers and padding. A smaller file can score better per byte even as quality falls.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="benchmarks/music-vbr-dark.svg">
  <img src="benchmarks/music-vbr-light.svg" alt="ViSQOL and points per megabyte across Velvet and LAME V0–V9 and Opus VBR settings from 64 to 320 kbps.">
</picture>

We matched Velvet and Opus to [five LAME file sizes](benchmarks/README.md#music-vbr) within 0.04%
across the 32 clips. Opus led on points per MB at all five sizes.

| LAME preset | Mean kbps | Velvet pts/MB | LAME pts/MB | Opus pts/MB |
|---|---:|---:|---:|---:|
| V0 | 248.7 | 7.78 | 7.65 | 7.93 |
| V2 | 183.0 | 9.70 | 9.94 | 10.75 |
| V4 | 146.7 | 11.86 | 11.77 | 13.34 |
| V6 | 109.5 | 15.53 | 14.45 | 17.41 |
| V8 | 83.9 | 18.20 | 12.64 | 22.31 |

### Listener model results

A separate test used 77 to 80 clips per bitrate that were never used for tuning. They include music of many kinds,
known problem clips, single instruments and speech in stereo and mono. LAME is version 4.1 beta with `-q 2`.

The score is a blend of 15 measures fitted to the listening tests of ODAQ, in points on a scale from 0 to 100. Twice the bitrate
is worth about 40 points at 48 kbps, 32 at 128 and 25 at 256. The table shows points above LAME and the share of clips
on which Velvet MP3 is ahead.

| kbps | points | clips | | kbps | points | clips |
|---:|---:|---:|---|---:|---:|---:|
| 32 | +12.8 | 71 of 78 | | 112 | +12.0 | 78 of 78 |
| 40 | +19.4 | 75 of 77 | | 128 | +14.2 | 77 of 77 |
| 48 | +24.9 | 79 of 80 | | 160 | +15.3 | 80 of 80 |
| 56 | +23.9 | 78 of 78 | | 192 | +12.7 | 78 of 78 |
| 64 | +22.4 | 78 of 78 | | 224 | +11.9 | 78 of 78 |
| 80 | +18.9 | 78 of 78 | | 256 | +11.0 | 78 of 78 |
| 96 | +15.7 | 77 of 77 | | 320 | +11.9 | 77 of 77 |

LAME had to keep the sample rate of the input here. In an earlier test that let LAME go down to 24 kHz while keeping Velvet at MPEG-1 rates, the lead
shrinks to 1.8 points at 32 kbps (44 of 78 clips) and 9.4 at 40 kbps.

VBR, with Velvet's quality set so that all files together are as large as LAME's: against `-V 0` +7.7 (90 of 91 clips),
`-V 2` +8.4 (88 of 91), `-V 4` +10.6 (90 of 91), `-V 9` +39.4 (91 of 91). At the same number Velvet's files are 4 to 7% larger
than LAME's from `-V 0` to `-V 4`.
Against Helix Ultra's VBR, at the same average size from 96 to 200 kbps: +3.1 points, ahead on 396 of 474.

A second model that had no part in the tuning (the 2f-model) agrees, on a scale from 0 to 100:

| kbps | LAME | Velvet MP3 |
|---:|---:|---:|
| 48 | 35.0 | 45.1 |
| 64 | 44.9 | 57.9 |
| 96 | 66.6 | 78.8 |
| 128 | 80.5 | 91.9 |
| 192 | 99.4 | 99.8 |

Encoding a file five times in a row at 128 kbps, by the same model on 27 tuning clips: LAME falls from 80 to 31 points, Velvet MP3 from 94 to 93,
as it finds its own values again. With a cut between the generations, which prevents that, LAME falls to 40 and Velvet MP3 to 66.

These are predictions, not ears, and they can miss short moments: a voice made of rapid pulses had the highest score and
sounded worst, until a listener said so. From 192 kbps up nearly everything is hard to tell from the original anyway. The clips on which
LAME or Helix wins are mostly fast, dense attacks (castanets, hi-hats).

### Lower sample rates

For MPEG-2 and MPEG-2.5 the same kind of test used 21 to 24 unseen clips per setting, already at the output rate. Each of the 71
settings has its own opponent: the best on average of LAME 4.1 and 3.100 at three `-q` levels each. CDPAM was left out of the blend.
The table shows points above LAME by bitrate, and the clips on which Velvet MP3 is ahead.

| Hz | | kbps: points | clips |
|---:|---|---|---:|
| 24000 | mono | 8: +1.5, 16: +6.1, 24: +16.6, 32: +20.6, 40: +10.6, 48: +8.3, 64: +10.0, 96: +14.9 | 190 of 192 |
| 24000 | stereo | 8: +1.1, 16: +4.9, 24: +11.2, 32: +22.1, 48: +26.4, 64: +12.2, 80: +12.6, 96: +13.3, 128: +17.0, 160: +18.7 | 224 of 231 |
| 22050 | mono | 8: +2.9, 16: +7.1, 24: +16.5, 32: +18.9, 48: +11.6, 64: +15.8 | 144 of 144 |
| 22050 | stereo | 8: +1.8, 16: +6.2, 24: +14.9, 32: +21.9, 48: +24.0, 64: +12.2, 96: +19.3 | 156 of 159 |
| 16000 | mono | 8: +2.9, 16: +16.7, 24: +20.7, 32: +11.0, 48: +13.0, 64: +19.1 | 143 of 144 |
| 16000 | stereo | 8: +1.6, 16: +11.4, 24: +23.2, 32: +25.4, 48: +12.2, 64: +14.9, 96: +21.0 | 158 of 162 |
| 12000 | mono | 8: +3.5, 16: +14.7, 24: +14.4, 32: +14.9 | 96 of 96 |
| 12000 | stereo | 8: +2.4, 16: +17.5, 24: +24.8, 32: +17.2, 48: +18.7 | 109 of 114 |
| 11025 | mono | 8: +3.9, 16: +14.6, 24: +13.7, 32: +14.8 | 96 of 96 |
| 11025 | stereo | 8: +3.1, 16: +21.8, 24: +26.4, 32: +14.1, 48: +17.4 | 113 of 117 |
| 8000 | mono | 8: +12.0, 16: +12.4, 24: +15.4, 32: +17.7 | 95 of 96 |
| 8000 | stereo | 8: +7.0, 16: +19.8, 24: +15.6, 32: +18.6, 48: +21.6 | 116 of 117 |

On speech, PESQ agrees. ViSQOL agrees too, except that it puts both about level at 8 kbps in most modes, and at 16 kbps at 22.05 and 24 kHz.
Everything sounds poor there: choose 8 kHz instead, as Velvet does by itself at 8 kbps.
On tuning clips, VBR was ahead of LAME at the same size in all seven combinations of rate and channels tested.

## Speed

Throughput in multiples of real time on an idle Apple M5 Max. We timed the encoder in 0.1.2,
Velvet 0.1.1 and LAME 4.1 beta 1 on the same ten-minute stereo file at 44.1 kHz.
Each number is the median of [three runs](benchmarks/README.md#speed). LAME used one thread and `-q 2` for CBR.

| Setting | Velvet, 1 thread | 0.1.1, 1 thread | LAME | Velvet, 18 threads | 0.1.1, 18 threads |
|---|---:|---:|---:|---:|---:|
| `-b 64` | 218 | 218 | 185 | 781 | 784 |
| `-b 128` | 195 | 194 | 137 | 781 | 781 |
| `-b 320` | 176 | 176 | 117 | 765 | 766 |
| `-a 128` | 220 | 220 | — | 977 | 986 |
| `-V 0` | 249 | 301 | 252 | 1,093 | 1,150 |
| `-V 0.213` | 265 | 315 | — | 1,109 | 1,169 |
| `-V 1` | 312 | 322 | 260 | 1,173 | 1,180 |
| `-V 2` | 318 | 321 | 265 | 1,185 | 1,187 |

On this recording the extra high-frequency detail at V0 cost 17% in single-thread throughput
and 5% with 18 threads. CBR and ABR throughput stayed within 1% of 0.1.1.

## License

Velvet MP3 is dedicated to the public domain under [CC0 1.0](LICENSE-CC0). If you prefer a license, you may use it
under [0BSD](LICENSE-0BSD) instead. Do whatever you want with it. No credit is needed, and there is no warranty.

[`tools/minimp3.h`](https://github.com/lieff/minimp3) is also CC0. It is only used to generate tables and to check output.

The standalone browser page also includes a separate [Symphonia decoder](web/input/NOTICES) under MPL 2.0 for reading audio.
Its [source and locked build manifest](https://github.com/marcoarment/velvet-mp3-comparisons/tree/74cc28fd66ef524c042d1c75824324aa1f4cbd18/decoder)
are in the comparisons project. Only the browser page bundles this decoder. The Velvet MP3 encoder itself remains dependency-free.
