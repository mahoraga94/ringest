use clap::{CommandFactory, Parser};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Parser)]
#[command(
    name = "ringest",
    about = "ringest - offline fast gitingest in rust",
    long_about = "ringest reads files and directories, filters them, and writes a clean ingest file.\n\
                  By default it creates per‑path output files (dir → dirname.txt).",
    version,
    after_help = "\x1b[1;36mExamples:\x1b[0m\n  \
                  \x1b[33m.\x1b[0m              → \x1b[32mcurrent.txt\x1b[0m\n  \
                  \x1b[33msrc/main.rs\x1b[0m    → \x1b[32mmain.rs.txt\x1b[0m\n  \
                  \x1b[33m--ext rs,toml src/\x1b[0m   → only .rs and .toml files\n  \
                  \x1b[33m-o bundle.txt src/\x1b[0m   → single file\n  \
                  \x1b[33m--stdout src/\x1b[0m        → prints to terminal"
)]
struct Cli {
    #[arg(help = "Files or directories to ingest (leave empty to see this help)")]
    paths: Vec<String>,

    #[arg(
        long = "ext",
        value_name = "EXT1,EXT2",
        value_delimiter = ',',
        help = "Include only files with these extensions (case‑insensitive)"
    )]
    extensions: Vec<String>,

    #[arg(
        long = "min-size",
        value_name = "SIZE",
        help = "Exclude files smaller than SIZE (e.g., 1K, 2M)"
    )]
    min_size: Option<String>,

    #[arg(
        long = "max-size",
        value_name = "SIZE",
        help = "Exclude files larger than SIZE"
    )]
    max_size: Option<String>,

    #[arg(short = 'a', long = "include-hidden", help = "Include hidden files/directories")]
    include_hidden: bool,

    #[arg(
        long = "exclude",
        value_name = "PATTERN",
        help = "Exclude paths matching this glob pattern (repeatable)"
    )]
    exclude: Vec<String>,

    #[arg(
        short = 'o',
        long = "output",
        value_name = "FILE",
        help = "Write everything to a single output file"
    )]
    output: Option<PathBuf>,

    #[arg(
        long = "stdout",
        help = "Print output to stdout instead of creating per‑path files",
        conflicts_with = "output"
    )]
    stdout: bool,

    #[arg(short = 's', long = "summary", help = "Only print file count and total size")]
    summary: bool,

    #[arg(short = 'q', long = "quiet", help = "Suppress progress information")]
    quiet: bool,

    #[arg(long = "no-parallel", help = "Disable parallel file reading")]
    no_parallel: bool,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("\x1b[31;1merror:\x1b[0m {}", e);
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let c = match Cli::try_parse() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e);
            std::process::exit(1);
        }
    };

    if c.paths.is_empty() {
        Cli::command().print_help()?;
        return Ok(());
    }

    let exts: HashSet<String> = c.extensions.iter().map(|e| e.trim().to_lowercase()).collect();
    let min_b = c.min_size.as_deref().map(parse_size).transpose()?;
    let max_b = c.max_size.as_deref().map(parse_size).transpose()?;
    let excl_pats: Vec<glob::Pattern> = c.exclude.iter().filter_map(|p| glob::Pattern::new(p).ok()).collect();
    let start = Instant::now();

    let mut all = Vec::new();
    for raw in &c.paths {
        let p = PathBuf::from(raw);
        if p.is_dir() {
            walk(&p, c.include_hidden, &excl_pats, &mut all)?;
        } else {
            if !c.include_hidden && hid(&p) {
                continue;
            }
            if excl(&p, &excl_pats) {
                continue;
            }
            all.push(p);
        }
    }

    let filt: Vec<PathBuf> = all
        .into_iter()
        .filter(|f| {
            if !exts.is_empty() {
                match f.extension().and_then(|e| e.to_str()) {
                    Some(e) if exts.contains(&e.to_lowercase()) => {}
                    _ => return false,
                }
            }
            if let Ok(m) = fs::metadata(f) {
                if let Some(min) = min_b {
                    if m.len() < min {
                        return false;
                    }
                }
                if let Some(max) = max_b {
                    if m.len() > max {
                        return false;
                    }
                }
            } else {
                return false;
            }
            true
        })
        .collect();

    if filt.is_empty() {
        if !c.quiet {
            if !exts.is_empty() {
                eprintln!(
                    "\x1b[1;33mwarning:\x1b[0m no files matched extension filter (extensions: {})",
                    exts.iter().cloned().collect::<Vec<_>>().join(", ")
                );
            } else {
                eprintln!("\x1b[1;33mwarning:\x1b[0m no files matched the criteria.");
            }
        }
        return Ok(());
    }

    let n = filt.len();
    let tsize: u64 = filt.par_iter().filter_map(|f| fs::metadata(f).ok().map(|m| m.len())).sum();

    if c.summary {
        eprintln!(
            "{} \x1b[1;36m files, {} total\x1b[0m",
            n, human_size(tsize)
        );
        return Ok(());
    }

    if !c.quiet {
        eprintln!(
            "\x1b[1;36mProcessing\x1b[0m {} files ({} total) …",
            n, human_size(tsize)
        );
    }

    let res: Vec<(PathBuf, Option<String>)> = if c.no_parallel {
        filt.iter()
            .map(|f| {
                let ct = read_blk(f, !c.quiet);
                (f.clone(), ct)
            })
            .collect()
    } else {
        filt.par_iter()
            .map(|f| {
                let ct = read_blk(f, !c.quiet);
                (f.clone(), ct)
            })
            .collect()
    };

    if c.stdout || c.output.is_some() {
        let mut out: Box<dyn Write> = if let Some(p) = c.output {
            Box::new(BufWriter::new(File::create(p)?))
        } else {
            Box::new(io::stdout().lock())
        };
        for (_, ct) in res {
            if let Some(content) = ct {
                write!(out, "{}", content)?;
            }
        }
        out.flush()?;
    } else {
        let mut per: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
        for (fp, ct) in res {
            if let Some(content) = ct {
                let o = of(&c.paths, &fp);
                per.entry(o).or_default().push(content);
            }
        }
        for (op, blocks) in per {
            let mut file = BufWriter::new(File::create(&op)?);
            for b in blocks {
                write!(file, "{}", b)?;
            }
            file.flush()?;
            if !c.quiet {
                eprintln!("  \x1b[32mcreated\x1b[0m {}", op.display());
            }
        }
    }

    if !c.quiet {
        let dur = start.elapsed();
        eprintln!("\x1b[1;36mDone\x1b[0m in {:.2}s", dur.as_secs_f64());
    }

    Ok(())
}

fn of(i_pths: &[String], f: &Path) -> PathBuf {
    for raw in i_pths {
        let p = Path::new(raw);
        if f.starts_with(p) {
            let name = if p == Path::new(".") {
                "current".to_string()
            } else {
                p.file_name()
                    .unwrap_or_else(|| p.as_os_str())
                    .to_string_lossy()
                    .into_owned()
            };
            return PathBuf::from(format!("{}.txt", name));
        }
    }
    PathBuf::from("unknown.txt")
}

fn read_blk(fp: &Path, w: bool) -> Option<String> {
    let mut s = String::new();
    let mut file = match File::open(fp) {
        Ok(f) => f,
        Err(e) => {
            if w {
                eprintln!("\x1b[1;31merror:\x1b[0m cannot open {}: {}", fp.display(), e);
            }
            return None;
        }
    };
    if file.read_to_string(&mut s).is_err() {
        return None;
    }
    let hdr = format!("\n{}\n", "─".repeat(60));
    let nm = fp.display().to_string();
    let sep = "┄".repeat(20) + " :— ";
    Some(format!("{}\n{}\n{}\n{}\n", hdr, nm, sep, s))
}

fn walk(root: &Path, hidden_ok: bool, excl_pats: &[glob::Pattern], dst: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let ents = match fs::read_dir(&d) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("\x1b[1;33mwarning:\x1b[0m cannot read {}: {}", d.display(), e);
                continue;
            }
        };
        for e in ents {
            let e = match e {
                Ok(e) => e,
                Err(e) => {
                    eprintln!("\x1b[1;33mwarning:\x1b[0m entry error in {}: {}", d.display(), e);
                    continue;
                }
            };
            let p = e.path();
            if !hidden_ok && hid(&p) {
                continue;
            }
            if excl(&p, excl_pats) {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else {
                dst.push(p);
            }
        }
    }
    Ok(())
}

fn hid(p: &Path) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.starts_with('.') && n != "." && n != "..")
        .unwrap_or(false)
}

fn excl(p: &Path, pats: &[glob::Pattern]) -> bool {
    if pats.is_empty() {
        return false;
    }
    let ps = p.to_string_lossy();
    pats.iter().any(|pat| pat.matches(&ps))
}

fn parse_size(s: &str) -> Result<u64, String> {
    let s = s.trim().to_lowercase();
    if s.is_empty() {
        return Err("empty size".into());
    }
    let (num, suf) = s
        .find(|c: char| !c.is_ascii_digit())
        .map(|i| s.split_at(i))
        .unwrap_or((s.as_str(), ""));
    let base: u64 = num.parse().map_err(|_| format!("invalid number: {}", num))?;
    let mult = match suf {
        "k" | "kb" => 1024,
        "m" | "mb" => 1024 * 1024,
        "g" | "gb" => 1024 * 1024 * 1024,
        "" => 1,
        _ => return Err(format!("unknown suffix: {}", suf)),
    };
    Ok(base * mult)
}

fn human_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    format!("{:.1} {}", v, UNITS[u])
}