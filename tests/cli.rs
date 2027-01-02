//! The command-line tool, run as a program on files in a folder of its own.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A folder that goes away with the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("velvetmp3-cli-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn put(&self, name: &str, data: &[u8]) {
        std::fs::create_dir_all(self.path(name).parent().unwrap()).unwrap();
        std::fs::write(self.path(name), data).unwrap();
    }

    fn get(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.path(name)).ok()
    }

    /// Exit code, standard output and messages of a run inside the folder.
    fn run<S: AsRef<std::ffi::OsStr>>(&self, args: &[S]) -> (i32, Vec<u8>, String) {
        self.run_to(args, Stdio::piped())
    }

    fn run_to<S: AsRef<std::ffi::OsStr>>(&self, args: &[S], out: Stdio) -> (i32, Vec<u8>, String) {
        let run = Command::new(env!("CARGO_BIN_EXE_velvetmp3")).args(["-t", "1"]).args(args).current_dir(&self.0).stdin(Stdio::null()).stdout(out).stderr(Stdio::piped()).output().unwrap();
        let said = String::from_utf8_lossy(&run.stderr).into_owned();
        assert!(!said.contains("panicked"), "{said}");
        (run.status.code().unwrap_or(-1), run.stdout, said)
    }

    /// Names of all files below the folder.
    fn names(&self) -> Vec<String> {
        fn walk(at: &Path, out: &mut Vec<String>) {
            for e in std::fs::read_dir(at).unwrap() {
                let e = e.unwrap();
                out.push(e.file_name().to_string_lossy().into_owned());
                if e.file_type().unwrap().is_dir() {
                    walk(&e.path(), out);
                }
            }
        }
        let mut names = Vec::new();
        walk(&self.0, &mut names);
        names.sort();
        names
    }

    /// Nothing is left of the files that are written under another name first.
    fn is_tidy(&self) -> bool {
        self.names().iter().all(|n| !n.ends_with(".tmp"))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn help_and_version() {
    let dir = Folder::new("help");
    let (code, help, _) = dir.run(&["--help"]);
    assert_eq!(code, 0);
    assert!(help.starts_with(b"usage: velvetmp3 "));
    let (code, version, _) = dir.run(&["--version"]);
    assert_eq!(code, 0);
    assert_eq!(version, concat!("Velvet MP3 ", env!("CARGO_PKG_VERSION"), "\n").as_bytes());
}

fn tone(n: usize) -> impl Iterator<Item = i16> {
    (0..n).map(|i| (8000.0 * (i as f32 * 0.05).sin()) as i16)
}

/// A tenth of a second in mono.
fn wav() -> Vec<u8> {
    let mut w = b"RIFF\x98\x22\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x44\xac\0\0\x88\x58\x01\0\x02\0\x10\0data\x74\x22\0\0".to_vec();
    w.extend(tone(4410).flat_map(i16::to_le_bytes));
    w
}

/// The same as FLAC with plain samples, or only the first of its frames.
fn flac(whole: bool) -> Vec<u8> {
    let mut f = b"fLaC\x80\0\0\x22\0\x64\0\x64\0\0\0\0\0\0".to_vec();
    f.extend((44100u64 << 44 | 15 << 36 | 4410).to_be_bytes());
    f.extend([0; 16]);
    let x: Vec<i16> = tone(4410).collect();
    for (i, x) in x.chunks(210).enumerate().take(if whole { 21 } else { 9 }) {
        let start = f.len();
        f.extend([0xff, 0xf8, 0x60, 0, i as u8, x.len() as u8 - 1]);
        let crc8 = f[start..].iter().fold(0u8, |c, &b| (0..8).fold(c ^ b, |c, _| c << 1 ^ if c >> 7 == 1 { 7 } else { 0 }));
        f.extend([crc8, 2]);
        f.extend(x.iter().flat_map(|x| x.to_be_bytes()));
        let crc = f[start..].iter().fold(0u16, |c, &b| (0..8).fold(c ^ (b as u16) << 8, |c, _| c << 1 ^ if c >> 15 == 1 { 0x8005 } else { 0 }));
        f.extend(crc.to_be_bytes());
    }
    f
}

fn is_mp3(data: Option<Vec<u8>>) -> bool {
    data.is_some_and(|d| d.len() > 400 && d[0] == 0xff && d[1] == 0xfb)
}

#[test]
fn the_input_is_never_overwritten() {
    let f = Folder::new("same");
    let wav = wav();
    for name in ["x.dat", "song", "w.mp3", "b.wave", "other.bin", "d/t.mp3", "d/u.wav"] {
        f.put(name, &wav);
    }
    let mut runs: Vec<Vec<&str>> = vec![
        vec!["x.dat", "x.dat"],
        vec!["song", "./song"],
        vec!["song", "d/../song"],
        vec!["w.mp3"],
        vec!["-o", "d", "d/t.mp3"],
        vec!["-o", "d", "d/u.wav", "d/t.mp3"],
        vec!["-o", ".", "d/u.wav", "w.mp3", "x.dat"],
        // another file of audio, by its name or by what is in it
        vec!["x.dat", "b.wave"],
        vec!["x.dat", "other.bin"],
        vec!["x.dat", "new.WAV"],
        vec!["x.dat", "new.flac"],
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("x.dat", f.path("link.out")).unwrap();
        std::fs::hard_link(f.path("x.dat"), f.path("hard.out")).unwrap();
        runs.push(vec!["x.dat", "link.out"]);
        runs.push(vec!["x.dat", "hard.out"]);
    }
    let before = f.names();
    for run in &runs {
        let (code, out, said) = f.run(run);
        assert_eq!((code, out.len()), (1, 0), "{run:?}: {said}");
        assert!(said.contains("would be overwritten"), "{run:?}: {said}");
        assert_eq!(f.names(), before, "{run:?}");
        for name in ["x.dat", "song", "w.mp3", "b.wave", "other.bin", "d/t.mp3", "d/u.wav"] {
            assert!(f.get(name).unwrap() == wav, "{run:?} changed {name}");
        }
    }
    // what is allowed
    runs = vec![vec!["x.dat"], vec!["song", "song.mp3"], vec!["-o", "d", "d/u.wav", "x.dat"], vec!["-o", "d", "d/u.wav"]];
    for run in &runs {
        assert_eq!(f.run(run).0, 0, "{run:?}");
    }
    for name in ["x.mp3", "song.mp3", "d/u.mp3", "d/x.mp3"] {
        assert!(is_mp3(f.get(name)), "{name}");
    }
    assert!(f.is_tidy());
}

#[test]
fn names_that_differ_in_case_collide() {
    let f = Folder::new("case");
    for name in ["one/Song.wav", "two/song.wav", "two/SONG.flac", "other.wav"] {
        f.put(name, &wav());
    }
    for pair in [["one/Song.wav", "two/song.wav"], ["two/song.wav", "two/SONG.flac"]] {
        let (code, _, said) = f.run(&["-o", "out", "other.wav", pair[0], pair[1]]);
        assert_eq!(code, 1);
        assert!(said.contains(pair[0]) && said.contains(pair[1]) && said.contains("capital letters"), "{said}");
        assert!(!f.path("out").exists());
    }
    let (code, _, said) = f.run(&["-o", "out", "one/Song.wav", "other.wav"]);
    assert_eq!(code, 0, "{said}");
    assert!(is_mp3(f.get("out/Song.mp3")) && is_mp3(f.get("out/other.mp3")));
    assert!(f.is_tidy());
}

#[test]
fn a_failed_run_leaves_what_was_there() {
    let f = Folder::new("fail");
    f.put("good.wav", &wav());
    f.put("good.flac", &flac(true));
    f.put("cut.flac", &flac(false));
    f.put("out.mp3", b"old");
    // the error comes after much of the audio
    let (code, _, said) = f.run(&["cut.flac", "out.mp3"]);
    assert_eq!(code, 1);
    assert!(said.contains("cut.flac: the FLAC file ends too early, after 1890 of 4410 samples"), "{said}");
    assert_eq!(f.get("out.mp3").unwrap(), b"old");
    assert_eq!(f.run(&["cut.flac"]).0, 1);
    assert_eq!(f.run(&["-b", "100", "good.wav", "out.mp3"]).0, 1);
    assert_eq!(f.get("out.mp3").unwrap(), b"old");
    assert_eq!(f.names(), ["cut.flac", "good.flac", "good.wav", "out.mp3"]);
    // the same with many files: the good ones are done
    let (code, _, said) = f.run(&["-o", "all", "cut.flac", "good.wav"]);
    assert_eq!(code, 1);
    assert!(said.contains("1 of 2 files failed"), "{said}");
    assert_eq!(f.names(), ["all", "cut.flac", "good.flac", "good.mp3", "good.wav", "out.mp3"]);
    // standard output gets what there is, and the error shows in the exit code
    let (code, out, _) = f.run(&["cut.flac", "-"]);
    assert!(code == 1 && out.len() < 400);
    let (code, piped, _) = f.run(&["-b", "128", "good.flac", "-"]);
    assert!(code == 0 && is_mp3(Some(piped.clone())));

    // a good run replaces the file, and keeps who may read it
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(f.path("out.mp3"), std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    assert_eq!(f.run(&["-b", "128", "good.flac", "out.mp3"]).0, 0);
    let file = f.get("out.mp3").unwrap();
    assert!(is_mp3(Some(file.clone())));
    // FLAC and WAV are the same audio, and a file differs from a pipe only in its first frame, which is complete
    assert_eq!(f.run(&["-b", "128", "good.wav"]).0, 0);
    assert!(f.get("good.mp3").unwrap() == file);
    assert_eq!((file.len(), &file[417..]), (piped.len(), &piped[417..]));
    assert!(file[..417] != piped[..417]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{FileTypeExt, PermissionsExt};
        assert_eq!(std::fs::metadata(f.path("out.mp3")).unwrap().permissions().mode() & 0o777, 0o600);
        // a file that may not be written stays
        std::fs::set_permissions(f.path("out.mp3"), std::fs::Permissions::from_mode(0o400)).unwrap();
        if std::fs::OpenOptions::new().write(true).open(f.path("out.mp3")).is_err() {
            assert_eq!(f.run(&["good.wav", "out.mp3"]).0, 1);
            assert!(f.get("out.mp3").unwrap() == file);
        }
        // behind a link, the file is replaced and the link stays
        f.put("real.mp3", b"old");
        std::os::unix::fs::symlink("real.mp3", f.path("link.mp3")).unwrap();
        assert_eq!(f.run(&["-b", "128", "good.wav", "link.mp3"]).0, 0);
        assert!(std::fs::symlink_metadata(f.path("link.mp3")).unwrap().file_type().is_symlink());
        assert!(f.get("real.mp3").unwrap() == file);
        // a device is written to, not replaced
        assert_eq!(f.run(&["good.wav", "/dev/null"]).0, 0);
        assert!(std::fs::metadata("/dev/null").unwrap().file_type().is_char_device());
    }
    assert!(f.is_tidy());
}

#[cfg(unix)]
#[test]
fn arguments_need_not_be_text() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let f = Folder::new("bytes");
    f.put("x.wav", &wav());
    let odd = OsStr::from_bytes(b"caf\xe9.wav");
    let x = OsStr::new("x.wav");
    for option in ["--title", "--comment", "-b", "-V", "-t"] {
        let (code, _, said) = f.run(&[OsStr::new(option), OsStr::from_bytes(b"\xff\xfe"), x]);
        assert_eq!(code, 1);
        assert!(said.contains(&format!("the value of {option} is not valid text")), "{said}");
    }
    for option in ["--cover", "--chapters"] {
        let (code, _, said) = f.run(&[OsStr::new(option), odd, x]);
        assert_eq!(code, 1);
        assert!(said.starts_with("velvetmp3: caf"), "{said}");
    }
    assert!(!f.path("x.mp3").exists());
    // not every disk takes such a name
    let there = std::fs::write(f.0.join(odd), wav()).is_ok();
    let (code, _, said) = f.run(&[odd]);
    assert_eq!(code, if there { 0 } else { 1 }, "{said}");
    assert_eq!(f.0.join(OsStr::from_bytes(b"caf\xe9.mp3")).exists(), there);
    if there {
        assert_eq!(f.run(&[OsStr::new("-o"), OsStr::from_bytes(b"\xff"), odd, x]).0, 0);
        assert!(f.0.join(OsStr::from_bytes(b"\xff/caf\xe9.mp3")).exists());
    }
}

#[cfg(unix)]
#[test]
fn a_terminal_gets_no_mp3() {
    use std::io::IsTerminal;
    // the end of a new terminal that programs like this one are given to write to; not every system has it
    let Ok(terminal) = std::fs::OpenOptions::new().read(true).write(true).open("/dev/ptmx") else {
        return;
    };
    if !terminal.is_terminal() {
        return;
    }
    let f = Folder::new("tty");
    f.put("x.wav", &wav());
    for run in [["x.wav", "-"], ["-", "-"]] {
        let (code, _, said) = f.run_to(&run, terminal.try_clone().unwrap().into());
        assert_eq!(code, 1);
        assert!(said.contains("does not go to a terminal"), "{said}");
    }
    // a pipe is fine
    let (code, out, _) = f.run(&["x.wav", "-"]);
    assert!(code == 0 && is_mp3(Some(out)));
}

#[test]
fn mistakes_have_clear_messages() {
    let f = Folder::new("small");
    f.put("x.wav", &wav());
    let (code, _, said) = f.run(&["-o", "folder"]);
    assert_eq!(code, 1);
    assert!(said.contains("-o FOLDER needs files"), "{said}");
    assert!(!f.path("folder").exists());
    for kbps in ["7", "321", "0"] {
        let (code, _, said) = f.run(&["-a", kbps, "x.wav"]);
        assert_eq!(code, 1);
        assert!(said.contains("8 to 320") && !said.contains("112"), "{said}");
    }
    assert_eq!(f.names(), ["x.wav"]);
    assert_eq!(f.run(&["-a", "33", "x.wav"]).0, 0);
    assert!(is_mp3(f.get("x.mp3")));
}

#[test]
fn a_repeated_option_counts_once() {
    let f = Folder::new("twice");
    f.put("x.wav", &wav());
    f.put("a.jpg", &[0xff, 0xd8, 1, 2, 3]);
    f.put("b.png", &[0x89, b'P', b'N', b'G', 4, 5]);
    f.put("c.txt", "0 One <not a link: really>\n0:01 Two <https://example.com/caf\u{e9}?q=1>\n".as_bytes());
    let (code, _, said) = f.run(&["--title", "a", "--cover", "a.jpg", "--title", "b", "--cover", "b.png", "--chapters", "c.txt", "x.wav"]);
    assert_eq!(code, 0, "{said}");
    let mp3 = f.get("x.mp3").unwrap();
    let count = |part: &[u8]| mp3.windows(part.len()).filter(|w| *w == part).count();
    // one title of the file and one for each chapter
    assert_eq!((count(b"TIT2"), count(b"APIC"), count(b"image/png"), count(b"WXXX")), (3, 1, 1, 1));
    assert_eq!(count(b"https://example.com/caf%C3%A9?q=1"), 1);
}
