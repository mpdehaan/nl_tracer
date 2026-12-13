//! `tracer`: command-line entry point.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;
use tracer_render::{RenderSettings, demo, output, render};

const USAGE: &str = "\
tracer: render scenes described in natural language (M0: built-in demo scenes)

USAGE:
    tracer render [OPTIONS]

OPTIONS:
    --scene <name>     built-in scene: showcase, blackbody   [default: showcase]
    --out <path>       PNG to write                          [default: out/<scene>.png]
    --width <px>                                             [default: 960]
    --height <px>                                            [default: 540]
    --spp <n>          samples per pixel                     [default: 256]
    --depth <n>        maximum bounces                       [default: 24]
    --seed <n>         same seed, same image                 [default: 1]
    --exposure <stops>                                       [default: 0]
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
        None | Some("help" | "--help" | "-h") => {
            print!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command '{other}'; try `tracer help`")),
    }
}

fn parse<T: std::str::FromStr>(flag: &str, value: &str) -> Result<T, String> {
    value.parse().map_err(|_| format!("{flag}: can't read '{value}'"))
}

fn render_cmd(args: &[String]) -> Result<(), String> {
    let mut settings = RenderSettings::default();
    let mut scene_name = "showcase".to_string();
    let mut out: Option<PathBuf> = None;
    let mut exposure = 0.0;

    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--scene" => scene_name = value.clone(),
            "--out" => out = Some(PathBuf::from(value)),
            "--width" => settings.width = parse(flag, value)?,
            "--height" => settings.height = parse(flag, value)?,
            "--spp" => settings.samples_per_pixel = parse(flag, value)?,
            "--depth" => settings.max_depth = parse(flag, value)?,
            "--seed" => settings.seed = parse(flag, value)?,
            "--exposure" => exposure = parse(flag, value)?,
            _ => return Err(format!("unknown option {flag}\n\n{USAGE}")),
        }
    }

    let mut scene = demo::by_name(&scene_name)
        .ok_or_else(|| format!("no scene '{scene_name}'; available: {}", demo::NAMES.join(", ")))?;
    scene.build();

    let out = out.unwrap_or_else(|| PathBuf::from(format!("out/{scene_name}.png")));
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
    }

    let start = Instant::now();
    let image = render(&scene, &settings);
    output::write_png(&image, &out, exposure).map_err(|e| format!("writing {}: {e}", out.display()))?;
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
