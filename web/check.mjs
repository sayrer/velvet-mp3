// node check.mjs velvetmp3.wasm: uses the module as a stranger would, also wrongly, and looks for memory that is lost
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { load } from "./velvetmp3.js";

const here = new URL(".", import.meta.url);
const wasm = fs.readFileSync(process.argv[2]);
// to watch the memory of an instance, and to make one fail
let memory, trap = false;
const real = WebAssembly.instantiate;
const instantiate = async (...a) => {
  const made = await real(...a);
  memory = made.instance.exports.memory;
  const push = made.instance.exports.velvet_push;
  const exports = { ...made.instance.exports, velvet_push: (...b) => { if (trap) throw new WebAssembly.RuntimeError("unreachable"); return push(...b); } };
  return { instance: { exports } };
};
WebAssembly.instantiate = instantiate;
const { Encoder, encode } = await load(wasm);
const size = () => memory.buffer.byteLength;
const tone = (n, f = 0.05) => Float32Array.from({ length: n }, (_, i) => 0.4 * Math.sin(i * f));
const cbr = { sampleRate: 44100, channels: 2, mode: "cbr", kbps: 128 };
/** Runs `f` often and fails if the memory of the instance keeps growing. */
const steady = (f) => {
  for (let i = 0; i < 20; i++) f();
  const before = size();
  for (let i = 0; i < 200; i++) f();
  assert.equal(size(), before);
};

// settings are checked before anything is made
assert.throws(() => new Encoder({ ...cbr, mode: "CBR" }), /mode must be "cbr", "abr" or "vbr", not "CBR"/);
assert.throws(() => new Encoder({ ...cbr, mode: "toString" }), /mode must be/);
assert.throws(() => new Encoder({ channels: 2 }), /sampleRate must be a number/);
assert.throws(() => new Encoder({ ...cbr, kbps: "many" }), /kbps must be a number/);
assert.throws(() => new Encoder({ ...cbr, outputRate: -1 }), /outputRate must be a number/);
assert.throws(() => new Encoder({ ...cbr, channels: 3 }), /channels must be 1 or 2/);
assert.throws(() => new Encoder({ ...cbr, quality: "2" }), /quality must be a number/);
assert.throws(() => new Encoder(), /sampleRate/);
assert.throws(() => new Encoder({ ...cbr, kbps: 129 }), /bitrate/);
assert.throws(() => new Encoder({ sampleRate: 44100, channels: 1, quality: NaN }), /quality/);
assert.throws(() => encode([], { sampleRate: 44100 }), /channels must be 1 or 2/);
assert.throws(() => encode([tone(10)], { sampleRate: 44100, mode: "CBR" }), /mode must be/);
steady(() => assert.throws(() => new Encoder({ ...cbr, kbps: 129 })));

for (const outputRate of [8000, 11025, 12000, 16000, 22050, 24000]) {
  const mp3 = encode([tone(44100)], { sampleRate: 44100, outputRate, mode: "cbr", kbps: 24 });
  assert.equal(mp3[1], outputRate < 16000 ? 0xe3 : 0xf3);
  assert.equal(String.fromCharCode(...mp3.slice(13, 17)), "Info");
}
assert.throws(() => new Encoder({ ...cbr, outputRate: 22050, kbps: 192 }), /bitrate/);

// the input must fit the encoder
{
  const e = new Encoder(cbr);
  assert.equal(e.outputRate, 44100);
  const snap = new Uint8Array(memory.buffer).slice();
  assert.throws(() => e.push([tone(100)]), /needs an array of 2 channel/);
  assert.throws(() => e.push([tone(100), tone(100), tone(100)]), /needs an array of 2 channel/);
  assert.throws(() => e.push(tone(100)), /needs an array/);
  assert.throws(() => e.push([tone(5000), tone(100)]), /same length/);
  assert.throws(() => e.push([tone(100), tone(5000)]), /same length/);
  assert.throws(() => e.push([tone(100), new Float64Array(100)]), /Float32Array/);
  assert.throws(() => e.push([tone(100), Array(100).fill(0)]), /Float32Array/);
  assert.throws(() => e.push([tone(100), undefined]), /Float32Array/);
  assert.deepEqual(new Uint8Array(memory.buffer), snap);
  // and it still works after all that
  const whole = encode([tone(100000), tone(100000, 0.03)], cbr);
  const parts = [];
  for (const [from, to] of [[0, 1], [1, 40000], [40000, 40000], [40000, 100000]]) parts.push(e.push([tone(100000).subarray(from, to), tone(100000, 0.03).subarray(from, to)]));
  const end = e.finish();
  const mp3 = Buffer.concat([...parts, end.data]);
  mp3.set(end.header, 0);
  assert.ok(end.header.length > 0 && mp3.length > 10000);
  assert.ok(mp3.equals(Buffer.from(whole)));

  // after the end every call is refused before it touches the memory, where other encoders live by now
  const other = new Encoder(cbr);
  const after = new Uint8Array(memory.buffer).slice();
  const loud = [new Float32Array(40000).fill(1e30), new Float32Array(40000).fill(1e30)];
  assert.throws(() => e.push(loud), /finished or freed/);
  assert.throws(() => e.finish(), /finished or freed/);
  e.free();
  e.free();
  assert.equal(e.outputRate, 44100);
  assert.deepEqual(new Uint8Array(memory.buffer), after);
  other.push([tone(1000), tone(1000)]);
  other.free();
  other.free();
  assert.throws(() => other.push(loud), /finished or freed/);
  assert.throws(() => other.finish(), /finished or freed/);
}

// an encoder beside a misused one writes the same stream as one alone
{
  const run = (rogue) => {
    const a = new Encoder(cbr);
    a.push([tone(1000), tone(1000)]);
    a.finish();
    const b = new Encoder({ ...cbr, channels: 1 });
    const parts = [], x = tone(300000);
    for (let at = 0; at < x.length; at += 10000) {
      parts.push(b.push([x.subarray(at, at + 10000)]));
      if (rogue) assert.throws(() => a.push([new Float32Array(32768).fill(NaN), new Float32Array(32768).fill(NaN)]));
    }
    const end = b.finish();
    return Buffer.concat([...parts, end.data, end.header]);
  };
  assert.ok(run(false).equals(run(true)));
}

// nothing is lost: not by free() without finish(), not by errors in the middle of encode()
steady(() => {
  const e = new Encoder(cbr);
  assert.throws(() => e.push([tone(100)]));
  e.free();
});
steady(() => new Encoder(cbr).finish());
steady(() => assert.throws(() => encode([tone(100), tone(50)], cbr), /same length/));
steady(() => assert.throws(() => encode([tone(100), tone(100)], cbr, () => { throw new Error("stop"); }), /stop/));
steady(() => encode([tone(100), tone(100)], cbr));

// the worker of the page: after a trap the next job gets a new instance
{
  const source = ["velvetmp3.js", "worker.js"].map((name) => fs.readFileSync(new URL(name, here), "utf8")).join("").replaceAll(/^export /gm, "");
  const posted = [];
  const send = new Function("postMessage", `let onmessage;${source};return (data) => onmessage({ data });`)((m) => posted.push(m));
  const job = { wasm, pcm: [tone(50000), tone(50000)], settings: { sampleRate: 44100, mode: "cbr", kbps: 128 } };
  await send({ ...job, id: 1 });
  const first = memory;
  assert.ok(posted.at(-1).id === 1 && posted.at(-1).mp3.length > 1000 && posted.some((m) => m.done === 1));
  await send({ ...job, id: 2, settings: { ...job.settings, mode: "CBR" } });
  assert.match(posted.at(-1).error, /mode must be/);
  await send({ ...job, id: 3 });
  assert.ok(memory === first && posted.at(-1).mp3.length === posted.find((m) => m.id === 1 && m.mp3).mp3.length);
  trap = true;
  await send({ ...job, id: 4 });
  trap = false;
  assert.ok(posted.at(-1).id === 4 && /unreachable/.test(posted.at(-1).error));
  await send({ ...job, id: 5 });
  assert.ok(memory !== first && posted.at(-1).id === 5 && posted.at(-1).mp3.length > 1000);
}

// Exercise the actual embedded decoder without browser codec support. The two
// half-second 48 kHz fixtures have a positive left pulse and a negative right
// pulse. The M4A is ALAC and the MP4 contains AAC-LC alongside black video.
WebAssembly.instantiate = real;
{
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "velvetmp3-input-"));
  try {
    const page = path.join(folder, "encoder.html");
    const build = spawnSync(process.execPath, [fileURLToPath(new URL("build.mjs", here)), process.argv[2], page], { encoding: "utf8" });
    assert.equal(build.status, 0, build.stderr);
    const html = fs.readFileSync(page, "utf8");
    const source = JSON.parse(html.match(/^const INPUT_WORKER = (.+);$/m)[1]);
    let received;
    const send = new Function("postMessage", `let onmessage;${source}; return data => onmessage({ data });`)((m) => received = m);
    for (const ext of ["m4a", "mp4"]) {
      await send(fs.readFileSync(new URL("input/pulses." + ext, here)));
      assert.equal(received.rate, 48000, received.error);
      assert.equal(received.pcm.length, 2);
      const [left, right] = received.pcm;
      assert.ok(left.length >= 24000 && left.length === right.length);
      assert.ok(left.some((x) => x > .4) && right.some((x) => x < -.4));
      if (ext === "m4a") {
        assert.equal(left[3000], .75);
        assert.equal(right[12000], -.75);
      }
    }
    await send(encode([tone(44100)], { ...cbr, channels: 1 }));
    assert.equal(received.rate, 44100, received.error);
    assert.equal(received.pcm.length, 1);
    assert.ok(received.pcm[0].some((x) => x > .2));
    await send(new Uint8Array(32));
    assert.match(received.error, /No supported audio track/);
  } finally {
    fs.rmSync(folder, { recursive: true });
  }
}

// test.mjs says what it cannot read
{
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "velvetmp3-"));
  const chunk = (id, body) => {
    const head = Buffer.alloc(8);
    head.write(id, 0, "latin1");
    head.writeUInt32LE(body.length, 4);
    return Buffer.concat([head, body, Buffer.alloc(body.length & 1)]);
  };
  const fmt = (tag, channels, bits, real) => {
    const b = Buffer.alloc(real === undefined ? 16 : 40);
    b.writeUInt16LE(tag, 0);
    b.writeUInt16LE(channels, 2);
    b.writeUInt32LE(48000, 4);
    b.writeUInt16LE(bits, 14);
    if (real !== undefined) b.writeUInt16LE(real, 24);
    return chunk("fmt ", b);
  };
  const riff = (...chunks) => Buffer.concat([Buffer.from("RIFF\0\0\0\0WAVE"), ...chunks]);
  const x = tone(48000), ints = Buffer.alloc(96000), floats = Buffer.alloc(192000);
  x.forEach((v, i) => {
    ints.writeInt16LE(Math.round(v * 32768), 2 * i);
    floats.writeFloatLE(Math.round(v * 32768) / 32768, 4 * i);
  });
  const run = (bytes) => {
    fs.writeFileSync(path.join(folder, "in.wav"), bytes);
    fs.rmSync(path.join(folder, "out.mp3"), { force: true });
    const r = spawnSync(process.execPath, [fileURLToPath(new URL("test.mjs", here)), process.argv[2], path.join(folder, "in.wav"), path.join(folder, "out.mp3"), "cbr", "96"], { encoding: "utf8" });
    return { ...r, mp3: r.status === 0 ? fs.readFileSync(path.join(folder, "out.mp3")) : null };
  };
  try {
    const good = run(riff(fmt(1, 1, 16), chunk("LIST", Buffer.from("abc")), chunk("data", ints)));
    assert.equal(good.status, 0, good.stderr);
    assert.ok(good.mp3.equals(Buffer.from(encode([Float32Array.from(x, (v) => Math.round(v * 32768) / 32768)], { sampleRate: 48000, mode: "cbr", kbps: 96 }))));
    assert.ok(run(riff(fmt(0xfffe, 1, 32, 3), chunk("data", floats))).mp3.equals(good.mp3));
    for (const [bytes, text] of [
      [riff(fmt(1, 1, 16)), /no "data" chunk/],
      [riff(chunk("data", ints)), /no "fmt " chunk/],
      [Buffer.from("ID3\u0003 and so on"), /not a WAV file/],
      [riff(fmt(1, 1, 32), chunk("data", floats)), /format 1 with 32 bits is not supported/],
      [riff(fmt(3, 1, 64), chunk("data", floats)), /format 3 with 64 bits is not supported/],
      [riff(fmt(6, 1, 8), chunk("data", ints)), /format 6 with 8 bits is not supported/],
      [riff(fmt(0xfffe, 1, 16, 7), chunk("data", ints)), /format 7 with 16 bits is not supported/],
      [riff(fmt(1, 6, 16), chunk("data", ints)), /6 channels are not supported/],
    ]) {
      const r = run(bytes);
      assert.equal(r.status, 1);
      assert.match(r.stderr, text);
      assert.doesNotMatch(r.stderr, /\n\s+at /);
    }
  } finally {
    fs.rmSync(folder, { recursive: true });
  }
}
console.log("Web module: ok");
