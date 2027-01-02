# Velvet MP3: scope and design

Status: complete and tuned; results are in the [README](README.md). Open: listening tests, a run on x86 (the identity test in
`tests/same.rs` will tell), hardware players, and a lawyer's review of provenance.

## Layout
- `src/`: the encoder. `encoder.rs` streaming, allocation of bits, bitstream; `quant.rs` the quantizer; `model.rs` and `spectrum.rs`
  the psychoacoustic model; `params.rs` every tuned constant; `filterbank.rs`, `fft.rs`, `huffman.rs`, `info.rs` (Info/Xing header),
  `resample.rs`, `tag.rs` (ID3), `math.rs`. `main.rs` and `input.rs` are the command-line tool.
- `capi/` C interface, `swift/` package around it, `web/` module and demo page, `tools/` generators of tables and a test decoder.
- `cargo build --features tune` reads constants from the environment (`PSY_PARAMS`, `ENC_PARAMS`).

## Goal
Replace LAME for general use: better quality at the same size, faster, memory-safe, permissively licensed.

## In scope
- All indexed Layer III rates for MPEG-1, MPEG-2 and MPEG-2.5. CBR, ABR, and
  quality-targeted VBR. Mono and stereo, with per-frame mid/side.
- Long, start, short and stop blocks; scalefac_scale, preflag, subblock gain, bit reservoir.
- Xing/Info header with seek table, encoder delay and padding, for gapless playback.
- Streaming (bounded delay) and whole-file encoding. Any usual input rate from 8 to 192 kHz can be resampled to any of the nine output rates.
- ID3v2.3 tags with cover and chapters.
- Rust API, C ABI, Swift package (XCFramework), command-line tool.

## Out of scope
Free format, intensity stereo, decoding, LAME option or ABI compatibility, 32-bit CPUs.

## Low sampling frequencies

MPEG-2 and MPEG-2.5 keep the 576-line transform. Analysis still runs in pairs of granules, but each granule gets
its own stereo decision, bit allocation and frame. An odd final granule can end a stream. Side information occupies
9 bytes in mono or 17 in stereo. The reservoir offset has eight bits. Switched Huffman regions use the first eight
long bands or nine short window bands, including the wider bands at 8 kHz.

The quantizer uses the first non-intensity scalefactor table of ISO/IEC 13818-3, with implicit preflag zero.
Each of the four partitions uses the smallest width that fits its scalefactors. Apple builds use the portable quantizer here. For ABR, plan indexed frame sizes by the estimated
demand at a common price, then use the reservoir allocator on those capacities. Carry rounding error between chunks.
When a CBR frame is too small to hold the gapless metadata, only the initial Info frame uses a higher bitrate index.

MPEG-2 and MPEG-2.5 have their own constants (`set_mpeg2`, `set_mpeg25` in `params.rs`), nominal bitrates and prices for VBR. They came
from an evolution strategy on tuning clips, against the encoder with the MPEG-1 constants. The gain on unseen clips was 1.4 points
on average, and more in PESQ for speech. What changed most: more protection against pre-echo, less noise in the lowest bands and in the side channel.
The cutoff follows the bits per line (`cut`, `cut_slope`). Below one bit per line a narrower band helps speech by PESQ while ViSQOL
prefers a wide one; the slope is a compromise that keeps both at or above LAME nearly everywhere.
VBR prices aim at the sizes of LAME's files. LAME limits MPEG-2.5 to 64 kbps, so at -V 0 and -V 1 in stereo Velvet's files are larger.

## Decoder compatibility
Legal streams that common decoders get wrong; the encoder never writes them, and tests check for it.
- Mixed blocks: FFmpeg, and so Chrome, plays full-scale bursts.
- Scalefactors shared between granules (`scfsi`): after a seek FFmpeg may lack the first granule and decodes the
  second with stale scalefactors. Measured: up to 15 times the level around it. Going without costs 1 to 5% in
  Zimtohrli distance up to 96 kbps and nothing above.
- A channel's data that ends less than 32 bits before the end of the frame with another channel's behind it:
  libmpg123 loses its place.
- Gapless playback: FFmpeg cuts the padding only if the encoder name (9 bytes) in the Info/Xing frame starts with
  "LAME", "Lavf" or "Lavc"; CoreAudio fails with the last two. The nine-byte field therefore uses `LAME/VMP3`.
  A separate 20-byte note identifies Velvet MP3 when it fits.
- Length of CBR files: for an `Info` frame CoreAudio ignores the count of frames and takes the number of packets from the
  count of bytes and the bitrate, rounded up. Where the bytes are a whole number of frames it often finds one frame too
  many and plays 1152 samples of the padding: for 18% of all lengths at 32 kHz, where no frame is padded, and for a few
  at 44.1 kHz (343 frames at 128 kbps, 231 at 56); none was found at 48 kHz. So the header of a CBR file states one byte
  less than the file has, in both places (the bytes of the Xing part and the length of the music in the LAME part).
  `afinfo` then reports the right length for every count of frames that was tried: see the commit for the numbers.

## Platforms
- arm64 (NEON): iOS, macOS, Linux, Android, Windows.
- x86-64 with SSE2, which every such processor has, so that no choice at run time is needed. WebAssembly with SIMD.
- Output is bit-identical on every platform and for any thread count: own mathematical functions, no fused operations.
- The Cargo feature `apple` (Accelerate and Metal) is experimental and not a default feature. Known faults: its output
  differs from the portable build and may differ between machines; no GPU command is checked for errors, so a failed
  one gives damaged audio; its resampler counts in 32 bits and turns the output silent after 152 to 608 seconds; polish
  can write scalefactors that are too large for their field; it needs macOS 13.3 or iOS 16.4 and an Apple GPU.
  It must reproduce the portable output exactly, and fall back on any error, before it can be a default again.

## Provenance rules
- Sources allowed: ISO/IEC 11172-3, published papers, public-domain or permissive code, our own measurements.
- Nothing from LAME. That includes FLAME's quantizer (`flame_quant.h`): it was written inside LAME against LAME's
  data structures, so it is reimplemented from a written description of the ideas, not ported.
- The person or agent writing an encoder module must not have read the matching LAME source.
- The Huffman codes, the scalefactor bands and the prototype of the filterbank are those of the standard, derived from the
  CC0 decoder minimp3: `tools/gen_tables.py` reads its tables, `tools/window.c` measures its impulse responses.
- History of the model: it was first built as an external model behind a C interface for another encoder (`psy_new.h`,
  `src/ffi.rs`). That interface was removed on 2026-12-29, when the model became part of this encoder.
- The speed work of 2026-12-29 (vector code on the processor, and the Apple acceleration) was written by an agent with
  exposure to LAME's source. It was reviewed for similarity to LAME on 2026-12-30, and nothing was found.
- The speed work of 2026-12-31 was compared with the sources of LAME, Shine, Helix, twolame, mpg123, libmad and FFmpeg
  on the same day. One routine reads like LAME's: the CRC-16 of the Info header (`crc16` in `info.rs`), which LAME
  computes the same way in `CRC_update_lookup`. Both are the published "slicing-by-8" method (Kounavis and Berry, Intel,
  "Novel Table Lookup-Based Algorithms for High-Performance CRC Generation", IEEE Transactions on Computers, 2008),
  and for this checksum the method leaves no choice in the form:
  - The header format fixes the checksum: CRC-16 with the polynomial 0xA001 (reflected 0x8005), low bit first.
  - Eight bytes per step need eight tables, where table `s` is the CRC of a byte followed by `s` zero bytes. Each follows
    from the one before by the one-table step, `t[s][i] = (t[s-1][i] >> 8) ^ t[0][t[s-1][i] & 0xff]`.
  - The state is 16 bits wide, so it can only enter the first two bytes of the eight; the other six index their tables
    directly. The first byte has seven bytes after it and takes table 7, and so on down to table 0 for the last.
  - Fewer than eight bytes at the end are left to the one-table loop, which is the textbook form that release 0.1.0 used for every byte.

  Any correct eight-table CRC-16 of this kind has these lines, whatever the order they are written in. The tables are
  computed at compile time from the polynomial; nothing is copied from LAME's table of constants.
- The history before 2026-12-30 was not published: the repository starts from the state of that day.
- The threshold in quiet follows the loudness of the passage (`quiet_level`, `quiet_slope`, `quiet_release`). That idea is
  publicly documented behaviour of other encoders; the formula and the constants are Velvet MP3's own.
- License: CC0-1.0 OR 0BSD, at the user's option. No credit is needed in any form. Contributions come under the same terms.
- Rust's standard library is linked in, and its license (MIT or Apache-2.0) asks for a notice. Compiler and libraries of
  other languages have similar terms; the lawyer should say whether that matters.
- A lawyer should review provenance before release.

## Pipeline
1. Analysis (independent per granule): filterbank, MDCT for each block type, psychoacoustics.
2. Rate-distortion curves (independent per granule and channel, for each stereo mode): for a set of
   bit budgets, the lowest perceptual cost and the settings that reach it.
3. Allocation (serial, cheap): choose one point on each curve, subject to the reservoir and the rate mode.
   CBR, ABR and VBR are the same solver with different constraints.
4. Final quantization and Huffman coding at the chosen points (independent per granule).
5. Packing (serial, cheap): bit reservoir placement, headers, seek table.

Only 3 and 5 depend on frame order. Streaming uses the same path with a sliding window.

### Average bitrate
- The price of a bit is the one at which the frames so far and those looked at ahead would have met the target together, so
  that quality stays even and easy passages pay for hard ones. Half an hour counts in full, what is older fades.
- What the stream took beyond the target is a debt that is paid back over 1500 frames. It counts whole frames as they are in
  the file: headers, and stuffing where a frame leaves more than the reservoir takes (the largest frames at 32 kHz).
- A frame whose data fits into the smallest frame even at the lowest price, as in digital silence, costs the same at any price.
  It is left out of the model, and what it saves is credit of at most a tenth of the target over those 1500 frames (four
  seconds' worth). So a file with long silence comes out below the target; the sound behind the silence gets at most a tenth
  more than its share. Before, a minute of silence paid for half a minute at 304 kbps with a target of 128.
- Measured on 10 to 120 seconds of synthetic music and noise at 32, 44.1 and 48 kHz, mono and stereo, 32 to 250 kbps: within
  1.8% of the target (before: up to +6% at 32 kHz, +5% at 32 kbps). Clips of 3 seconds: within 3.3% (before: 10%). Sound that
  cannot use the bits, like a pure tone at 250 kbps, stays below, as it should.

## What the experiments say
- Low bitrates: 32 kHz output beats 44.1 and 48 kHz up to 80 kbps in stereo and 48 in mono, by 4 to 5 points at the lowest. There are
  fewer frames per second, so less side information, and the lines are closer together. VBR uses that. CBR and ABR do not: there
  the treble of a full sample rate was preferred over the score, with the cutoffs of FLAME from 32 to 96 kbps (`lowpass`).
- Bits go to frames at one price per bit for the whole look-ahead. Everything that departs from that (evening out the distortion, more
  for sparse frames) only moved points from one clip to another. The exception is VBR, where short blocks get bits at a quarter
  of the price: that costs 1% in size and halves the worst losses.
- Bands that are louder than the time around them deserve less noise (`surge`). Within short blocks this holds even more.
- Windows of a short block mask their neighbours: 8 dB less per window (4 ms) afterwards, 14 dB before.
- Pulses less than a granule apart (buzzing voices) need short blocks too, though none of them rises from silence: hence the test
  of the envelope's mean against its geometric mean (`pulse`). Within short blocks the noise of a loud window reaches into the
  quiet ones beside it, which `short_strength` limits.
- The score is blind to that. It rated such a clip 14 points above LAME that a listener gave 25 of 100, against 100 for LAME.
  So a second measure goes with it: how much louder than the original a clip gets for 6 ms at a time between 1 and 6 kHz,
  after matching the levels (LAME plays 0.4 dB quieter). Check both whenever block types or short blocks change.
  Output at 32 kHz makes such sounds worse, as its blocks are longer.
- For short blocks, `pulse_gaps` looks for a dip in first-difference energy between two louder passages. As the dip deepens
  from 14 to 26 dB, the model gives quiet neighbours more weight and cuts the noise allowance at steep rises by up to 2.88 dB.
  Applying this at low rates or in ABR hurt `fatboy`. Protection ramps up from 1.25 to 1.45 nominal bits per sample per
  channel in CBR and VBR and stays off in ABR.
  At 128 kbps CBR on `fatboy`, RMS error from 1 to 6 kHz fell 0.54 dB just before attacks and 0.85 dB during them.
  The combined score rose 0.86 points while 2f fell 0.22. Across 281 clips at ten settings both scores barely moved on
  average. The listener reported no audible difference.
- Values of 0 and 1 can be coded as pairs or as quads, so the quads may start at any even line between the last value above 1
  and the last value that is not 0. `huffman::plan` chooses that start together with the regions and tables, and finds the fewest
  bits there are (a test compares it with trying every start). That saves 2.1% of the bits at 48 kbps, 1.3% at 64, 0.7% at 96,
  0.4% at 128 and 0.1% at 192, or 0.56, 0.33, 0.17, 0.09 and 0.05 points at the same bitrate. About half comes from regions
  of zeros, which table 0 codes for nothing. It runs in every count of bits; only at the end it gains a sixth less. One thread
  needs 7% more time at 48 kbps and 3% at 192, all threads 2% and less.
- Diffuse treble (cymbals, breath, applause, room) was too quiet, most of all in the side channel: at 64 kbps by 4 dB from 6 to
  10 kHz. The energy was not lost where bands were silent only. Half of it was in bands of zeros and ones that kept 63% of
  their energy, because the last refinement judged the removal of a one by the slope of the distortion. With two or three ones
  in a band that slope is far too small. From 6.1 kHz up (`lift_from`), long blocks now do three things with one measure, the
  distortion itself: ones are removed only if that pays (`trim_fused`); in bands that are spread evenly over their lines
  (`lift_even`), zeros become ones, largest lines first, until the energy of the band is reached, each only if distortion +
  price * bits falls (`lift`, known to the curves by `lift_curve`); and the same again within the quads once the tables are
  known (`lift_end`). No value above 1 comes from this. That gains 0.8, 1.2, 1.1, 0.8 and 0.5 points at 48, 64, 80, 96 and
  128 kbps in stereo, and the side is 1.3 to 2.6 dB louder from 6 to 12 kHz at 64 kbps, the mid up to 0.5 dB.
  The same from 2 kHz up would gain 0.4 points more, but the measure of noise between pulses rises by 0.1 dB at 48 kbps, and
  that is where the score has been wrong. A greater weight of the loss in such bands (`loss_side`, or by diffuseness) brings
  the level back too, and costs points at every strength. The lines that get ones repeat from granule to granule as often as
  before (23%), so their order needs no variation. It costs 5 to 8% of the time.
- No gain: rules that depend on the kind of content, weights by the change from frame to frame, weights by the louder channel, 44.1 kHz
  output for 48 kHz input.
- The constants are at their optimum: no single one gains more than 0.05 points when moved.

## Parallelism
- Threads split steps 1, 2 and 4 by frames: 741 times real time against 193 on 12 cores of two kinds.
- For many files at once use one thread for each.

## GPU
Not done. Of the time, about 15% is analysis; moving only that gains at most 1.18 times. The quantizer is the target worth trying: large,
independent and regular if every granule evaluates the same candidates. It would have to be twice as fast as all cores
together, or use clearly less energy, with the same output.

## Safety
- Safe Rust, except the C boundary and `src/arch`. `unsafe` is denied elsewhere by lint. SIMD comes from the compiler;
  where it does not, the intrinsics are in `src/arch`, each with a plain fallback, a proptest that compares the two, and Miri.
- Panics are caught at the C boundary and returned as errors.
- Fuzz every public entry point; check output with several independent decoders.

## Quality gates
- Compare with LAME's best setting for each mode at matched file size: CBR 64-320, ABR, V0, V2, V4.
- CBR is tested and tuned at every bitrate and sample rate of MPEG-1, in stereo and mono. Settings
  follow the bitrate smoothly; no table per rate. Velvet MP3 must be competitive with LAME and FLAME at each of them.
  Tune at about six bitrates; check the ones between, which show whether the settings interpolate well.
  From 224 up most metrics saturate: look at the worst clips and at noise-to-mask ratios, not only at averages.
- VBR must beat LAME's V0 at the same average bitrate, on the usual metrics, on the worst clips and by ear. That is
  the headline goal for VBR; V2 and V4 follow. Match the average over a whole set, not clip by clip.
- Rivals: LAME, FLAME, and Helix Ultra (hmp3 with a refitted model; CBR uses the stock model, VBR the new one, `-E1Z`
  adds a slow search). Helix is under the RPSL: run the program only, never read its encoder source.
- Zimtohrli (Google, Apache-2.0) is one of the metrics, as a test tool only. In its authors' own report it follows
  listening tests best, then ViSQOL. Helix Ultra was fitted to it, so there it favours Helix: judge that pair on all metrics.
- The tuner's target is a blend of metrics fitted to the listeners of ODAQ (Fraunhofer, Netflix; Creative Commons):
  Zimtohrli, HAAQI, CDPAM, log-spectral distances, noise-to-mask ratios, and our own detectors of pre-echo, warble,
  roughness, dropouts, stereo image and width, and the worst moments. It follows listeners at r = 0.88 on clips left
  out of the fit. ODAQ's damage is mostly heavier than that of MP3 above 192 kbps; the blend extrapolates there.
  ViSQOL is out: slow, and among the weaker predictors. The older set of ODAQ was part of Zimtohrli's training.
- The 2f-model is the referee: report it, never tune on it. It leaves its scale at 192 kbps and above.
- The `hold` sets of clips are never tuned on. Report wins and losses for each metric and each music type.
- Blind listening on the worst cases before claiming better quality, especially at 192 kbps and up.

## Quality search

### CBR dropouts

With very few bits per frame, estimates can exceed the budget even when real Huffman codes would fit.
The allocator used to accept an initial choice of an empty frame without measuring an alternative.
Now the first retry uses the median price level of the nonempty proposals in the chunk and lookahead,
or the middle level if there are none. A frame cannot request a level finer than its measured range.
If necessary, subsequent attempts move two levels coarser. The estimate correction for coded audio
leaves the cost of silence alone. An empty frame remains available so the reservoir can never go negative.

This fix applies to both builds. On 183 clips at 32 kbps the original had 1,664 granules with no
main-data bits during sustained input, the default build 37 and the quality build 29. The count requires
the corresponding 576 samples and each adjacent group to exceed −50 dBFS RMS. It is a diagnostic,
since a sweep above the cutoff can legitimately disappear. The regression test uses continuous
wideband noise. It fails on the original at the first frame checked.

### Deeper search

This was the Cargo feature `quality` and is now always on; the feature remains and does nothing. Try up to three configurations of scalefactor step and preflag.
Choose by measured distortion plus the price of the actual bits, then refine individual scalefactors
and global gain up to twice for the winner. Use 0.40 for rounding in the curves and 0.405 before
trimming at the reference bitrate. Allow diffuse long bands to regain energy from 2.5 kHz up.
No step may be so small that the largest line of a band exceeds the largest value of the format (8206):
such a choice counts as impossible, in the search and in the refinement. Cutting the value instead made
loud pure tones crackle at 224 kbps and above.

CBR gets six allocation rounds. For each frame, take the three nearest measured levels to the initial
choice and try combining their granules and channels. Never combine L/R with M/S. After each part,
discard prefixes that cost at least as many bits as another prefix of equal or lower distortion.
Only a complete frame rounds up to bytes. The final reservoir allocation retains all the original
measured points too. At most 81 combinations are added per frame.

### Measurements against 7fcc48e

Single-threaded CLI on agent2. The training and stress runs used separate material from the final
five holdout sets. Of 281 clips, eight lacked finite spectral or noise measurements. The table uses
the remaining 273 clips at each setting. A win is a positive change in the 16-metric listener model.
The intervals resample whole clips 20,000 times after averaging settings within each clip. They
describe variation across these clips, not the accuracy of the model or human preferences.

| Mode | Settings | Mean gain | 95% interval | Wins / comparisons | Total size change |
|---|---|---:|---:|---:|---:|
| CBR | All 14 rates | +0.926 | +0.894 to +0.958 | 3,354 / 3,822 | 0% |
| ABR | 32, 48, 64, 96, 128, 192, 256 | +0.679 | +0.607 to +0.749 | 1,482 / 1,911 | +0.02% |
| VBR | V0 through V9 | +0.647 | +0.617 to +0.679 | 2,437 / 2,730 | +0.15% |

CBR gained 2.63 points at 32 kbps, 1.09 at 64, 0.40 at 128, 0.26 at 192 and 0.26 at 320.
The default fix alone gained 0.70 points at 32 and 0.13 at 40. Portable CPU builds were compared
separately with their own baseline. With a subset of settings per clip they gained 1.05 points in
CBR, 0.90 in ABR and 0.93 in VBR.

The largest ABR loss was 14.61 points at a 32 kbps target. On that clip the original averaged
36.8 kbps and the quality build 32.1, with 29.5% fewer main-data bits. Among the 104 clips at
32 kbps where total main-data bits matched within 2%, mean gain was 1.73 points. Short files
at the lowest ABR settings are particularly sensitive to how the first chunk is calibrated.

The independent 2f model on the 254 stereo holdout clips gave CBR changes of +2.22, +1.56,
+1.24, +0.22, −0.39 and −0.09 at 32, 48, 64, 96, 128 and 160 kbps. The decrease at 128 was
consistent across sets. ABR gained 1.23 at 48 and 0.95 at 64 but lost 0.32 at 128.
VBR gained 0.69 at V9 and lost 0.60 at V6. Both V0 and V2 were near the model's ceiling.
CDPAM also slightly favored the original on average. Check cymbals and
pulses by ear. On the stress clip `L_hihat` at 64 kbps, the worst 6 ms excess between 1 and
6 kHz rose from 20.84 to 22.81 dB, even though the average across the holdout cases fell slightly.

Median of three runs on 120 seconds of 44.1 kHz stereo, including startup, as multiples of real time.

| Setting | Original | Default | Quality |
|---|---:|---:|---:|
| CBR 32 | 194 | 214 | 103 |
| CBR 128 | 171 | 178 | 96 |
| CBR 320 | 152 | 155 | 83 |
| ABR 128 | 194 | 196 | 112 |
| VBR V2 | 426 | 426 | 177 |
