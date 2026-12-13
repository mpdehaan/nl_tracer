//! `tracer`: command-line entry point.

mod progress;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use tracer_lang::Compiled;
use tracer_render::{RenderSettings, Scene, demo, output, render};
use tracer_scene::{Report, Understanding, World};

const USAGE: &str = "\
tracer: render scenes described in natural language

USAGE:
    tracer render <scene.yml> [OPTIONS]    render a scene file and print the report
    tracer render --demo <name> [OPTIONS]  render a built-in demo: showcase, blackbody
    tracer explain <scene.yml> [--best-effort]
                                           show what was understood, without rendering
    tracer compile <scene.yml> [--best-effort]
                                           print the scene as exact keys only: the prose
                                           turned into the keys a person could write
    tracer wishlist <scene.yml>... [--out <file.md>]
                                           list what wasn't understood across scenes, as an
                                           enhancement request for a person or for Claude

OPTIONS (override the file's render: section):
    --out <path>        PNG to write              [default: out/<name>.png]
    --width <px>
    --height <px>
    --spp <n>           samples per pixel
    --depth <n>         maximum bounces
    --seed <n>          same seed, same image
    --exposure <stops>
    --clamp <value>     cap indirect light per sample to cut fireflies (0 = off)
    --no-denoise        skip the edge-preserving noise filter (on by default)
    --quiet             don't print the report
    --best-effort       guess what vague words mean (\"a grid\" is 5 by 5) and report
                        each guess, instead of only reporting them
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("render") => render_cmd(&args[1..]),
        Some("explain") => explain_cmd(&args[1..]),
        Some("compile") => compile_cmd(&args[1..]),
        Some("wishlist") => wishlist_cmd(&args[1..]),
        None | Some("help" | "--help" | "-h") => {
            print!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command '{other}'; try `tracer help`")),
    }
}

fn parse<T: std::str::FromStr>(flag: &str, value: &str) -> Result<T, String> {
    value
        .parse()
        .map_err(|_| format!("{flag}: can't read '{value}'"))
}

fn compile_file(path: &Path, understanding: Option<Understanding>) -> Result<Compiled, String> {
    let src =
        std::fs::read_to_string(path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    tracer_lang::compile(&src, understanding).map_err(|e| format!("{}: {e}", path.display()))
}

/// A scene file as tracer reads every file: its prose compiled into exact
/// keys, then loaded. The report holds what both steps found.
fn load_file(
    path: &Path,
    understanding: Option<Understanding>,
) -> Result<(Compiled, World, Report), String> {
    let mut compiled = compile_file(path, understanding)?;
    let (world, loaded) = tracer_scene::load::load_document(&compiled.document, &compiled.origins);
    let mut report = std::mem::take(&mut compiled.report);
    report.entries.extend(loaded.entries);
    Ok((compiled, world, report))
}

/// The one scene file and whether `--best-effort` was given.
fn file_and_understanding<'a>(
    args: &'a [String],
    usage: &str,
) -> Result<(&'a Path, Option<Understanding>), String> {
    let best_effort = args.iter().any(|a| a == "--best-effort");
    let files: Vec<&String> = args.iter().filter(|a| *a != "--best-effort").collect();
    let [file] = files.as_slice() else {
        return Err(format!("usage: {usage}"));
    };
    Ok((
        Path::new(file.as_str()),
        best_effort.then_some(Understanding::BestEffort),
    ))
}

fn explain_cmd(args: &[String]) -> Result<(), String> {
    let (file, understanding) =
        file_and_understanding(args, "tracer explain <scene.yml> [--best-effort]")?;
    let (compiled, world, mut report) = load_file(file, understanding)?;
    tracer_scene::build(&world, &mut report);
    println!("what I understood\n-----------------\n{}", world.describe());
    if !compiled.read.is_empty() {
        println!("read from the prose (the same as these exact keys):");
        for line in &compiled.read {
            println!("  {line}");
        }
        println!();
    }
    if !compiled.unread.is_empty() {
        println!("sentences not understood:");
        for (at, text) in &compiled.unread {
            println!("  {at}: {}", text.replace('\n', " "));
        }
        println!();
    }
    print!("report\n------\n{report}");
    Ok(())
}

fn compile_cmd(args: &[String]) -> Result<(), String> {
    let (file, understanding) =
        file_and_understanding(args, "tracer compile <scene.yml> [--best-effort]")?;
    let compiled = compile_file(file, understanding)?;
    print!("{}", compiled.document.to_yaml());
    if !compiled.report.entries.is_empty() {
        eprint!("{}", compiled.report);
    }
    Ok(())
}

fn wishlist_cmd(args: &[String]) -> Result<(), String> {
    let mut files = Vec::new();
    let mut out = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--out" => out = Some(it.next().ok_or("--out needs a file")?.clone()),
            _ => files.push(PathBuf::from(arg)),
        }
    }
    if files.is_empty() {
        return Err("usage: tracer wishlist <scene.yml>... [--out <file.md>]".into());
    }
    let mut loaded = Vec::new();
    for path in &files {
        let (compiled, world, mut report) = load_file(path, None)?;
        tracer_scene::build(&world, &mut report);
        let name = path
            .file_name()
            .map_or("scene".into(), |s| s.to_string_lossy().into_owned());
        loaded.push((name, compiled, report));
    }
    let results: Vec<tracer_scene::wishlist::FileResult> = loaded
        .iter()
        .map(
            |(name, compiled, report)| tracer_scene::wishlist::FileResult {
                name,
                report,
                prose: &compiled.unread,
            },
        )
        .collect();
    let text = tracer_scene::wishlist::wishlist(&results);
    match out {
        Some(path) => {
            std::fs::write(&path, &text).map_err(|e| format!("writing {path}: {e}"))?;
            println!("wrote {path}");
        }
        None => print!("{text}"),
    }
    Ok(())
}

#[derive(Default)]
struct Overrides {
    width: Option<u32>,
    height: Option<u32>,
    spp: Option<u32>,
    depth: Option<u32>,
    seed: Option<u64>,
    exposure: Option<f64>,
    clamp: Option<f64>,
    denoise: Option<bool>,
}

fn render_cmd(args: &[String]) -> Result<(), String> {
    let mut file: Option<PathBuf> = None;
    let mut demo_name: Option<String> = None;
    let mut out: Option<PathBuf> = None;
    let mut quiet = false;
    let mut understanding = None;
    let mut o = Overrides::default();

    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if arg == "--quiet" {
            quiet = true;
            continue;
        }
        if arg == "--best-effort" {
            understanding = Some(Understanding::BestEffort);
            continue;
        }
        if arg == "--no-denoise" || arg == "--denoise" {
            o.denoise = Some(arg == "--denoise");
            continue;
        }
        if !arg.starts_with("--") {
            if file.replace(PathBuf::from(arg)).is_some() {
                return Err("give one scene file".into());
            }
            continue;
        }
        let value = it.next().ok_or_else(|| format!("{arg} needs a value"))?;
        match arg.as_str() {
            "--demo" | "--scene" => demo_name = Some(value.clone()),
            "--out" => out = Some(PathBuf::from(value)),
            "--width" => o.width = Some(parse(arg, value)?),
            "--height" => o.height = Some(parse(arg, value)?),
            "--spp" => o.spp = Some(parse(arg, value)?),
            "--depth" => o.depth = Some(parse(arg, value)?),
            "--seed" => o.seed = Some(parse(arg, value)?),
            "--exposure" => o.exposure = Some(parse(arg, value)?),
            "--clamp" => o.clamp = Some(parse(arg, value)?),
            _ => return Err(format!("unknown option {arg}\n\n{USAGE}")),
        }
    }

    let (name, scene, mut settings, mut exposure) = match (&file, &demo_name) {
        (Some(path), None) => {
            let (_, world, mut report) = load_file(path, understanding)?;
            let built = tracer_scene::build(&world, &mut report);
            if report.has_errors() || !quiet {
                print!("{report}");
            }
            if report.has_errors() {
                return Err(format!("{} has errors; nothing rendered", path.display()));
            }
            let name = path
                .file_stem()
                .map_or("scene".into(), |s| s.to_string_lossy().into_owned());
            (name, built.scene, built.settings, built.exposure)
        }
        (None, Some(d)) => {
            let mut scene: Scene = demo::by_name(d)
                .ok_or_else(|| format!("no demo '{d}'; available: {}", demo::NAMES.join(", ")))?;
            scene.build();
            let settings = RenderSettings {
                samples_per_pixel: 256,
                ..RenderSettings::default()
            };
            (d.clone(), scene, settings, 0.0)
        }
        (None, None) => return Err(format!("give a scene file or --demo <name>\n\n{USAGE}")),
        (Some(_), Some(_)) => return Err("give a scene file or --demo, not both".into()),
    };
    settings.width = o.width.unwrap_or(settings.width);
    settings.height = o.height.unwrap_or(settings.height);
    settings.samples_per_pixel = o.spp.unwrap_or(settings.samples_per_pixel);
    settings.max_depth = o.depth.unwrap_or(settings.max_depth);
    settings.seed = o.seed.unwrap_or(settings.seed);
    settings.clamp = o.clamp.unwrap_or(settings.clamp);
    settings.denoise = o.denoise.unwrap_or(settings.denoise);
    exposure = o.exposure.unwrap_or(exposure);

    let out = out.unwrap_or_else(|| PathBuf::from(format!("out/{name}.png")));
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
    }

    let source = file
        .as_ref()
        .map_or(name.clone(), |p| p.display().to_string());
    eprintln!(
        "rendering {source} ({}x{}, {} spp)",
        settings.width, settings.height, settings.samples_per_pixel
    );
    let start = Instant::now();
    let image = progress::with_bar(settings.height as usize, |rows| {
        render(&scene, &settings, Some(rows))
    });
    output::write_png(&image, &out, exposure)
        .map_err(|e| format!("writing {}: {e}", out.display()))?;
    println!(
        "wrote {} ({}x{}, {} spp, {} primitives) in {:.1}s",
        out.display(),
        settings.width,
        settings.height,
        settings.samples_per_pixel,
        scene.primitive_count(),
        start.elapsed().as_secs_f64()
    );
    Ok(())
}
