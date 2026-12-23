use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Cursor, Read, Write},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const HASH: &str = "a3e6958ce2100966f4e207778e4cdbe72788214148c7f4bfd042ba365498deb3";
const MOD: &[u8] = include_bytes!("../../target/release/flappy.dll");
const PC: &[u8] = include_bytes!("../../target/release/FlappyDesktop.exe");
// RCDATA IDs 101 through 108, shared with the game.
const FILES: [&str; 8] = [
    "assets/gfx/atlas.png",
    "res/raw/atlas.txt",
    "res/drawable-xxxhdpi/ic_launcher.png",
    "assets/sounds/sfx_point.ogg",
    "assets/sounds/sfx_swooshing.ogg",
    "assets/sounds/sfx_die.ogg",
    "assets/sounds/sfx_hit.ogg",
    "assets/sounds/sfx_wing.ogg",
];

#[link(name = "kernel32")]
extern "system" {
    fn BeginUpdateResourceW(path: *const u16, delete: i32) -> isize;
    fn UpdateResourceW(
        handle: isize,
        kind: *const u16,
        name: *const u16,
        lang: u16,
        data: *const u8,
        len: u32,
    ) -> i32;
    fn EndUpdateResourceW(handle: isize, discard: i32) -> i32;
}
fn populate(path: &Path, template: &[u8], assets: &[Vec<u8>]) -> Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(template)?;
    drop(file);
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // Only the new file in our fresh output directory is modified.
    unsafe {
        let handle = BeginUpdateResourceW(wide.as_ptr(), 0);
        if handle == 0 {
            return Err(io::Error::last_os_error().into());
        }
        for (i, data) in assets.iter().enumerate() {
            if UpdateResourceW(
                handle,
                10 as *const u16,
                (101 + i) as *const u16,
                0,
                data.as_ptr(),
                data.len() as u32,
            ) == 0
            {
                let err = io::Error::last_os_error();
                EndUpdateResourceW(handle, 1);
                return Err(err.into());
            }
        }
        if EndUpdateResourceW(handle, 0) == 0 {
            return Err(io::Error::last_os_error().into());
        }
    }
    let built = fs::read(path)?;
    for data in assets {
        if !built.windows(data.len()).any(|w| w == data) {
            return Err("Resource verification failed".into());
        }
    }
    println!(
        "  {}    SHA-256 {:x}",
        path.file_name()
            .unwrap()
            .to_string_lossy()
            .trim_end_matches(".partial"),
        Sha256::digest(&built)
    );
    Ok(())
}
fn sound(data: Vec<u8>) -> Result<Vec<u8>> {
    let mut reader = lewton::inside_ogg::OggStreamReader::new(Cursor::new(data))?;
    let channels = reader.ident_hdr.audio_channels as usize;
    if !(1..=2).contains(&channels) || reader.ident_hdr.audio_sample_rate != 44100 {
        return Err("Unexpected audio format".into());
    }
    let mut pcm = Vec::new();
    while let Some(samples) = reader.read_dec_packet_itl()? {
        for frame in samples.chunks_exact(channels) {
            let average = frame.iter().map(|v| i32::from(*v)).sum::<i32>() / channels as i32;
            pcm.extend_from_slice(&(average as i16).to_le_bytes());
        }
    }
    if pcm.is_empty() {
        return Err("Empty audio".into());
    }
    Ok(pcm)
}
fn load(path: &Path) -> Result<Vec<Vec<u8>>> {
    println!("\n[1/3] Checking {}", path.display());
    let f = fs::File::open(path)?;
    if !f.metadata()?.is_file() || f.metadata()?.len() != 915558 {
        return Err(
            "Wrong size. Use the original, unmodified 915558-byte APK, version 1.3 (4).".into(),
        );
    }
    let mut bytes = Vec::new();
    f.take(915559).read_to_end(&mut bytes)?;
    let hash = format!("{:x}", Sha256::digest(&bytes));
    println!("  SHA-256 {hash}");
    if hash != HASH {
        return Err(format!("Unsupported APK. Expected SHA-256 {HASH}").into());
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    println!("[2/3] Reading only these eight files. Converting sound to mono PCM.");
    let mut assets = Vec::new();
    for name in FILES {
        let mut data = Vec::new();
        zip.by_name(name)?.read_to_end(&mut data)?;
        if name.ends_with(".ogg") {
            data = sound(data)?;
            // The short wing clip ends inside the last Vorbis packet.
            if name.ends_with("sfx_wing.ogg") {
                data.truncate(27924);
            }
        }
        println!("  {name}  ({} bytes ready)", data.len());
        assets.push(data);
    }
    Ok(assets)
}
fn input(prompt: &str) -> Result<String> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut s = String::new();
    if io::stdin().read_line(&mut s)? == 0 {
        return Err("Input closed".into());
    }
    Ok(s.trim().to_owned())
}
fn locate(dir: &Path) -> Result<PathBuf> {
    let mut paths: Vec<_> = fs::read_dir(dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("apk")))
        .collect();
    paths.sort();
    if paths.len() == 1 {
        return Ok(paths.remove(0));
    }
    for (n, p) in paths.iter().enumerate() {
        println!("  {}  {}", n + 1, p.display());
    }
    let s =
        input("Drag your APK here and press Enter, paste its path, or enter a listed number: ")?;
    if let Ok(n) = s.parse::<usize>() {
        if n > 0 && n <= paths.len() {
            return Ok(paths.remove(n - 1));
        }
    }
    let p = PathBuf::from(s.trim_matches('"'));
    if !p.is_file() {
        return Err("APK not found. Check the path and try again.".into());
    }
    Ok(p)
}
fn run(args: Vec<std::ffi::OsString>) -> Result<()> {
    println!("FLAPPY BIRD   /   Local builder R13   /   Windows x64\nUse your own APK 1.3 (4). No downloads, uploads, installation or admin rights.\nThis tool creates private files beside itself. It never runs Android code.\n");
    let base = env::current_exe()?.parent().unwrap().to_owned();
    let mut mode = 0;
    let mut apk = None;
    for a in args {
        match a.to_str() {
            Some("--mod") => mode = 1,
            Some("--pc") => mode = 2,
            Some("--both") => mode = 3,
            Some("--help") => {
                println!("BuildLocal.exe [--mod | --pc | --both] [path-to-apk]");
                return Ok(());
            }
            _ if apk.is_none() => apk = Some(PathBuf::from(a)),
            _ => return Err("Provide only one APK".into()),
        }
    }
    let path = match apk {
        Some(p) => p,
        None => locate(&base)?,
    };
    println!("APK: {}", path.display());
    while mode == 0 {
        println!("\n  1   GTA VI phone mod     FlappyBird.asi   (requires VISE)\n  2   Standalone PC        FlappyBird.exe\n  3   Both\n  Q   Quit");
        match input("\nChoose 1, 2 or 3: ")?.as_str() {
            "1" => mode = 1,
            "2" => mode = 2,
            "3" => mode = 3,
            "Q" | "q" => return Ok(()),
            _ => println!("Please choose a listed option."),
        }
    }
    let assets = load(&path)?;
    let root = base.join("Private builds");
    fs::create_dir_all(&root)?;
    let mut index = 1;
    let out = loop {
        let p = root.join(format!("Build {index:03}"));
        match fs::create_dir(&p) {
            Ok(()) => break p,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => index += 1,
            Err(e) => return Err(e.into()),
        }
    };
    println!(
        "[3/3] Adding local resources to the selected native templates\n  {}",
        out.display()
    );
    for (flag, name, template) in [(1, "FlappyBird.asi", MOD), (2, "FlappyBird.exe", PC)] {
        if mode & flag != 0 {
            let tmp = out.join(format!("{name}.partial"));
            populate(&tmp, template, &assets)?;
            fs::rename(tmp, out.join(name))?;
        }
    }
    println!("\nReady. Keep these generated files private. They contain APK assets.");
    if mode & 1 != 0 {
        println!("GTA VI: Close the game. Copy ONLY FlappyBird.asi to the plugins folder in your VISE installation. Start GTA and open the phone tile.");
    }
    if mode & 2 != 0 {
        println!("PC: Double-click FlappyBird.exe. No GTA or VISE required.");
    }
    println!("Space / Xbox X / PS5 Cross plays by default. Select the gear for settings. Backspace / B / Circle exits the app.");
    Ok(())
}
fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let interactive = !args.iter().any(|a| a.to_string_lossy().starts_with("--"));
    let result = run(args);
    if let Err(e) = &result {
        eprintln!("\nStopped: {e}\nNo installed files were changed. Ignore any .partial files.");
    }
    if interactive {
        let _ = input("\nPress Enter to close. ");
    }
    if result.is_err() {
        std::process::exit(1);
    }
}
