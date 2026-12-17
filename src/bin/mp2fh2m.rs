use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mp2fh2m::convert_bytes;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        eprintln!(
            "Usage: mp2fh2m <input.mp2|mx2> [output.fh2m]\n       mp2fh2m <inputs...> -o <dir>"
        );
        return ExitCode::from(2);
    }

    let (inputs, out_dir, single_out) = parse_args(&args);
    if inputs.is_empty() {
        eprintln!("no input files");
        return ExitCode::from(2);
    }

    let mut failed = 0;
    for input in &inputs {
        let data = match fs::read(input) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("{}: {e}", input.display());
                failed += 1;
                continue;
            }
        };
        match convert_bytes(&data) {
            Ok(converted) => {
                let out = output_path(input, &converted.name, out_dir.as_deref(), single_out.as_deref());
                if let Some(parent) = out.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if let Err(e) = fs::write(&out, &converted.bytes) {
                    eprintln!("{}: write {}: {e}", input.display(), out.display());
                    failed += 1;
                    continue;
                }
                println!("{} -> {} ({}x{}, {} bytes)", input.display(), out.display(), converted.width, converted.width, converted.bytes.len());
                for w in &converted.warnings {
                    eprintln!("warning: {w}");
                }
            }
            Err(e) => {
                eprintln!("{}: {e}", input.display());
                failed += 1;
            }
        }
    }

    if failed > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn parse_args(args: &[String]) -> (Vec<PathBuf>, Option<PathBuf>, Option<PathBuf>) {
    let mut inputs = Vec::new();
    let mut out_dir = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-o" || args[i] == "--output-dir" {
            if i + 1 < args.len() {
                out_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
                continue;
            }
        }
        inputs.push(PathBuf::from(&args[i]));
        i += 1;
    }

    let single_out = if out_dir.is_none() && inputs.len() == 2 {
        let second = &inputs[1];
        let ext = second
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "fh2m" {
            let o = inputs.pop();
            o
        } else {
            None
        }
    } else {
        None
    };

    (inputs, out_dir, single_out)
}

fn output_path(input: &Path, map_name: &str, out_dir: Option<&Path>, single_out: Option<&Path>) -> PathBuf {
    if let Some(p) = single_out {
        return p.to_path_buf();
    }
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(map_name);
    let file = PathBuf::from(format!("{stem}.fh2m"));
    match out_dir {
        Some(dir) => dir.join(file),
        None => match input.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent.join(file),
            _ => file,
        },
    }
}
