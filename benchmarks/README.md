# Velvet MP3 quality measurements

Open the [CBR graphs](https://marcoarment.github.io/velvet-mp3/VELVET-COMPARISON.html#cbr) or [music graphs](https://marcoarment.github.io/velvet-mp3/VELVET-COMPARISON.html#music), or save the [standalone HTML file](../VELVET-COMPARISON.html) for offline use. The **Music · VBR** tab includes the settings matched to LAME V0 and a high bitrate view. Select a metric, hide curves with the legend or inspect a single point. The comparison table always includes every eligible encoder at the selected budget. The all-settings table and its CSV download follow the chart filters.

Music tooltips compare the visible lines at the same actual bitrate. Points that match the displayed rate to one decimal place show their measured score and preset. An ≈ marks a value interpolated between the two adjacent points on a line. Lines that do not reach the selected bitrate are omitted. The tables and CSV downloads contain measured results only.

## Results at a glance

At **64 kbps CBR** on the balanced set, the four-metric estimate put Velvet at 91.3 LAME-equivalent kbps, FLAME at 87.5, Apple HE-AAC at 90.7 and Opus (VBR) at 106.4. At **128 kbps**, the estimates were 184.4 for Velvet, 171.8 for FLAME and 183.7 for Opus (VBR). The estimates flatten when scores exceed the tested LAME range.

At the **LAME V0 music budget** of 248.7 actual kbps, Velvet V0.213 used 0.018% fewer bytes than LAME across 32 clips. Velvet led LAME on all five averages. It scored better on 30 clips for ViSQOL, 20 for CDPAM, 31 for Zimtohrli, 32 for spectral error and 31 for magnitude NMR. Opus had the highest mean ViSQOL. Velvet led on the other four measures.

Compared with Velvet 0.1.1 at V0.213, mean ViSQOL rose from 4.437 to 4.629 and Zimtohrli distance fell from 0.125 to 0.056. The other measures favored 0.1.1. CDPAM distance rose from 3.066 to 3.592, spectral error rose from 0.148 to 0.165 dB and magnitude NMR rose from −16.41 to −15.83 dB. These scores do not establish an audible preference.

| LAME budget | Actual kbps | Velvet pts/MB | LAME pts/MB | Opus pts/MB |
|---|---:|---:|---:|---:|
| V0 | 248.7 | 7.78 | 7.65 | 7.93 |
| V2 | 183.0 | 9.70 | 9.94 | 10.75 |
| V4 | 146.7 | 11.86 | 11.77 | 13.34 |
| V6 | 109.5 | 15.53 | 14.45 | 17.41 |
| V8 | 83.9 | 18.20 | 12.64 | 22.31 |

Here pts/MB means ViSQOL points above 1 per million bytes. Higher values reward smaller files, even when absolute quality falls. See the [settings](#music-vbr) and [metric definitions](#interpreting-the-scores) below.

## Data

- [samples.csv](samples.csv) identifies the 56 uncompressed stereo WAVs by digest. The frame counts, preroll and scored length are samples per channel. No audio is distributed.
- [scores.csv](scores.csv) records each of the 3,264 encodes, including complete bytes, decoder output rate before any final resampling, lag in input samples, fitted gain and objective scores. Join on `clip` for the suite and category. In the music suite MP3 settings are quality levels. Other settings are kbps.
- [means.csv](means.csv) contains equal-weight means by suite, category, encoder and setting. The `all` rows pool clips directly. The file rate is the mean of each file’s bytes × 8 / untrimmed seconds / 1,000. A blank denotes an inapplicable or unavailable value.
- [matrix.py](matrix.py) defines the complete matrix. [build.py](build.py) checks for missing, duplicate, nonfinite or unexpected observations and verifies the five size matches before generating the tables and report.

Run `python3 benchmarks/build.py` in the Velvet repository to regenerate the report, means and [light and dark README figures](charts.py) from the per-clip CSV. Run `python3 -m unittest discover -s benchmarks` to check coverage, interpolation, rate and efficiency calculations. Both commands use only the standard library.

### GitHub Pages

GitHub Pages serves the root of `main`. The home page forwards to the interactive report and preserves the selected tab. After updating measurements, run `python3 benchmarks/build.py` and commit the generated report and figures. To refresh the browser encoder, follow the build steps in the project README and set the output path to `encoder/index.html`. The listening test is published from its own repository.

## What was tested

On 1 January 2027, 42 available Macs in the scribe fleet re-encoded and scored all 3,264 files. Each worker verified the input digests. Velvet was built from the working tree with default features, `cargo build --locked --release`, rustc 1.101.0. The digests below identify the build.

The highest VBR settings now lower the threshold in quiet above 15.9 kHz at 44.1 and 48 kHz. We used the 32 music clips to adjust bit allocation for comparable total sizes at V0, V0.213 and V1. The change tapers out by V2. The music set therefore measures the effect of tuning on these clips. We also checked all 28 full-length excerpts from a separate music set (hold4), with no further size adjustments.

At V0.213 on this second set, Velvet used 2.7% fewer bytes than 0.1.1 and 1.6% more than LAME V0. The averages showed the same tradeoff as on the main set. Two quiet clips had no eligible frames in at least one channel for magnitude NMR, and one had no eligible spectral bands. We omitted missing measurements for all three encoders on the affected metric only.

| Second set | Mean bytes | ViSQOL ↑ (28) | CDPAM ↓ (28) | Zimtohrli ↓ (28) | Spectral error ↓ (27) | Magnitude NMR ↓ (26) |
|---|---:|---:|---:|---:|---:|---:|
| Velvet V0.213 | 462,118 | 4.664 | 3.139 | 0.048 | 0.178 | −15.43 |
| Velvet 0.1.1 V0.213 | 474,795 | 4.513 | 2.989 | 0.086 | 0.156 | −16.17 |
| LAME V0 | 454,788 | 4.581 | 3.818 | 0.095 | 0.331 | −13.51 |

### Build identifiers

| Input | SHA-256 |
|---|---|
| Velvet source list¹ | `3691a8c36fa531532cad5edf4121af0dc1dcca57c71a71780e9dc652627366af` |
| Velvet executable | `ccf4ba2bcd1649af4f415212a18b2008bdfc4b7d949e55cb80f83910ea34d8e3` |
| Stock LAME 4.1 beta 1 | `cda276af665e92e66d0589eedd4e63162cca8319be37e47c207a38ea09606fda` |
| FLAME, 18 December comparison build | `8cb7763250fe21079ca6179a5d23f37bb621c04cc99e7a1cef54f5e81c93a36e` |

¹ From the project root, `find src -type f | sort | xargs shasum -a 256 | shasum -a 256`.

### CBR and the Opus VBR reference

The 24 excerpts match the FLAME balanced manifest by SHA-256. There are eight each of speech, music and speech with music. All encoders received identical PCM16 input at 44.1 or 48 kHz. The balanced set was used in earlier encoder development. Do not treat it as an independent listening test.

- Velvet, stock LAME and FLAME preserve the input sample rate at all 14 MPEG-1 CBR settings from 32 through 320 kbps. Both LAME-based CLIs use joint stereo and quality 2. Each MP3 retains its normal header. We verified the frame headers, rate, stereo channel count and length of all 1,008 CBR MP3s.
- Apple HE-AAC v1 uses Core Audio `aach -s 0 -q 127` at 32, 40, 48, 56, 64 and 80 kbps. This uses the CBR strategy. The earlier FLAME comparison used the ABR strategy.
- Opus uses opus-tools 0.2 with libopus 1.6.1 at complexity 10. The graphs show Opus (VBR) using the unconstrained VBR settings from the FLAME comparison (`opus_vbr`). The CSVs retain all 1,824 encodes in this suite, including 336 hard-CBR Opus encodes (`opus`) omitted from the 1,488 plotted observations.

### Music VBR

32 stereo excerpts came from the Velvet holdout sets. We sampled 10 album clips each from hold2 and hold3, six live recordings and six problem clips from hold2. For each stratum we sampled from the 12-second entries in manifest order with Python’s `random.Random(20261230).sample`. Only the first excerpt of each live recording was eligible. The 15-second files include two seconds of preroll and one second of tail. Multiple excerpts may come from related recordings.

The 1,440 music encodes include V0 through V9 for both MP3 encoders, 15 unconstrained Opus targets from 64 to 320 kbps and 10 extra measured settings for matched sizes. VBR encoders choose their own sample rates. For each LAME budget we interpolated by total file size and tested fractional settings, refining the choices based only on bytes. One setting applies to every clip in a column. The table uses measured encodes, with no interpolation of quality.

| LAME | Mean bytes | Velvet | Opus target (kbps) |
|---|---:|---:|---:|
| V0 | 466,310 | V0.213 | 248.004 |
| V2 | 343,075 | V2.501 | 181.588 |
| V4 | 275,013 | V4.335 | 144.481 |
| V6 | 205,392 | V6.523 | 108.008 |
| V8 | 157,405 | V8.092 | 81.870 |

All ten total sizes differ from the corresponding LAME total by less than 0.04%. That guarantee applies only to the full music set. Tags and container overhead have a bigger effect on these short files than on whole songs.

## Speed

[Raw timings](timings.csv) cover 114 runs on agent2, an Apple M5 Max, on 1 January 2027. Each run started with at least 92% CPU idle. We repeated and trimmed a 44.1 kHz stereo music excerpt to 600 seconds and wrote PCM16 WAV (SHA-256 `3505bc1f5e786e1b0744e624983d6209565da6a1cfb3ef01a4c568820037dfad`). The table in the project README divides 600 by the median wall time of three CLI runs, varying their order. Velvet used `-q -t 1` or `-q -t 18`. LAME used `--silent` and, for CBR, `--cbr -q 2 -m j --resample 44100`. A dash indicates an untested setting.

For each build and setting, the Velvet output hashes matched across all repetitions and both thread counts. CBR, ABR and V2 also matched 0.1.1 byte for byte.

The cost depends on the recording. On the 32 music excerpts, [compare.py](../tools/compare.py) measured 8.3% more cycles at V0, 6.8% more at V0.213, 1.8% more at V1 and less than 0.1% change at V2. This single-thread test on the same idle M5 Max kept 596 of 768 pairs after excluding pairs that ran on different core types. On the tool’s three generated inputs V0 used 9.2% fewer cycles, so those inputs alone would have predicted the wrong direction.

## Interpreting the scores

The pipeline decodes MP3 through SoundFile, AAC through Core Audio and Opus through opusdec. It resamples to the source rate as needed, cross-correlates the downmixes within ±4,500 samples and fits one stereo gain on the scored interior. The results describe these excerpts and model predictions. They cannot establish audible differences, particularly at high rates where some measures saturate.

- **ViSQOL Audio** averages channel predictions at 48 kHz with the SVR model. Higher is better.
- **CDPAM** averages full four-second windows in each ear at 22.05 kHz. **Zimtohrli** uses the mean of the two 48 kHz channel distances. Both distances are multiplied by 1,000 and lower is better.
- **Log-spectral distance** measures RMS level error in active audible Bark bands through 20 kHz. Midrange and treble use 1–5 and 5–20 kHz. The dropout metric is the percentage of eligible 8–16 kHz cells attenuated more than 6 dB. **Magnitude NMR** measures the magnitude error relative to a masking estimate. Lower is better for all of these. Missing bands are omitted from that metric’s mean.
- **LAME equivalent** follows the FLAME four-metric method. Fit nondecreasing curves to LAME CBR means, reversing the sign of distances. Invert each curve in log bitrate and take the median of the ViSQOL, CDPAM, full-band spectral and magnitude NMR estimates. Flat matches use the lowest rate. A bound flags a clipped middle estimate outside 32–320 kbps. LAME itself follows the identity line.
- **Quality per byte** uses `(mean ViSQOL − 1) / mean file bytes`, scaled to a decimal MB. The V0 index is 100 times this ratio divided by the corresponding LAME V0 ratio on the same clips. Subtracting the scale minimum gives a score of 1 zero credit. This is a descriptive storage heuristic. It favors small files and is sensitive to the choice of scale. Compare the raw metrics at matched sizes before drawing conclusions.

## Rerunning the audio tests

The private audio, benchmark tools and comparator executables are external to Velvet. Use the FLAME repository’s measurement scripts in `benchmarks/comparison/run` at revision `7f495df`. Only the measurement helpers and prebuilt comparator executables are used. Keep the encoder clean room intact.

The run used Python 3.11, NumPy 2.4.6, SciPy 1.17.1, SoundFile 0.14.0, soxr 1.2.0, CDPAM 0.0.6 and PyTorch 2.15.0 on CPU with one thread per worker. CPU and GPU inference can give slightly different CDPAM distances. ViSQOL used revision `aeb3559` with the vectorized gammatone filter bank from the previous run. The standard binary also works with the scripts below. Workers called Zimtohrli in process using revision `3cd63ca` with Highway `2fb1869`.

Set `AUDIO` to the directory containing `clips`, `hold2` and `hold3`, and point `LAME`, `FLAME` and `VELVET` at the CLI binaries by absolute path. Set `VISQOL_HOME` to the checkout with `bazel-bin/visqol` and its model. Set `FLAME_REPO`, `ZIM_REPO` and `HIGHWAY` to the respective checkouts. Run from the Velvet project root in the scoring environment.

```sh
B="$PWD/benchmarks"
export PYTHONPATH="$FLAME_REPO/benchmarks/comparison/run"
export VECLIB_MAXIMUM_THREADS=1 OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1
WORK=$(mktemp -d)
cd "$WORK"
export ZIMT="$WORK/zimt"
clang++ -O3 -std=c++17 -I"$ZIM_REPO/cpp" -I"$HIGHWAY" "$B/zimt.cc" \
    "$ZIM_REPO/cpp/zimt/zimtohrli.cc" "$HIGHWAY"/hwy/{targets,per_target,abort,aligned_allocator}.cc -o "$ZIMT"
python3 "$B/run.py" prepare
python3 "$B/run.py" measure
python3 "$B/run.py" distance
python3 "$B/zim.py"
python3 "$B/build.py" "$WORK"
```

The work directory contains the encoded files and aligned PCM. Allow about 15 GB. The last command replaces the report and both result CSVs after validation. The pinned size matches are specific to these binaries and clips.
