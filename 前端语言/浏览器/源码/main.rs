//! Ayo desktop browser.
//! The window, its layout and all rendering are local; the build uses rustc
//! only and has no Cargo dependencies.

#![allow(dead_code)]

mod gfx;
mod browser;
#[path = "../../解释器/frontend.rs"]
mod frontend;

use std::env;
use std::path::PathBuf;
use std::process;

pub const LANGUAGE_NAME: &str = "Ayo";
pub const KEYWORDS: &[&str] = &["bi", "bibẹẹkọ", "nigba", "fun", "ninu", "iṣẹ", "pada", "ayipada", "je", "ooto", "iro", "kosi", "ati", "tabi", "ko", "da", "tesiwaju"];
pub const COMMENT_PREFIX: &str = "#";
pub const BUILTIN_NAMES: &[&str] = &["print", "write", "readfile", "writefile", "length", "type_of", "str", "num", "abs", "min", "max", "sqrt", "floor", "ceil", "range", "map", "filter", "reduce", "push", "pop", "join", "split", "upper", "lower", "trim", "substring", "contains", "index_of", "reverse", "sum", "avg", "prod", "concat", "sin", "cos", "exp", "log", "tẹjade", "ka", "gigun", "iwọn", "flip", "die", "choose", "weighted", "sample", "expect", "seed"];

pub struct Outcome {
    pub output: String,
    pub error: Option<String>,
}

fn interpreter_path() -> Option<PathBuf> {
    if let Some(path) = env::var_os("AYO_INTERPRETER") {
        let candidate = PathBuf::from(path);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Ok(exe) = env::current_exe() {
        let mut dir = exe.parent();
        while let Some(here) = dir {
            for relative in [
                ["后端语言", "解释器", "ayo"].as_slice(),
                ["解释器", "ayo"].as_slice(),
            ] {
                let mut candidate = here.to_path_buf();
                for part in relative {
                    candidate.push(part);
                }
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
            dir = here.parent();
        }
    }
    let candidate = PathBuf::from("后端语言").join("解释器").join("ayo");
    if candidate.is_file() {
        Some(candidate)
    } else {
        None
    }
}

pub fn execute(source: &str) -> Outcome {
    let interpreter = match interpreter_path() {
        Some(path) => path,
        None => {
            return Outcome {
                output: String::new(),
                error: Some(
                    "找不到 Ayo 解释器。请把解释器/ayo 与浏览器保留在同一个仓库，或把 AYO_INTERPRETER 指向解释器可执行文件。"
                        .to_string(),
                ),
            }
        }
    };
    match process::Command::new(&interpreter)
        .arg("eval")
        .arg(source)
        .output()
    {
        Ok(result) => {
            let output = String::from_utf8_lossy(&result.stdout).into_owned();
            let mut error = String::from_utf8_lossy(&result.stderr).trim_end().to_string();
            if !result.status.success() && error.is_empty() {
                error = format!("Ayo 解释器退出状态 {}", result.status.code().unwrap_or(-1));
            }
            let error = if error.is_empty() { None } else { Some(error) };
            Outcome { output, error }
        }
        Err(e) => Outcome {
            output: String::new(),
            error: Some(format!(
                "无法启动 Ayo 解释器 '{}': {}",
                interpreter.display(),
                e
            )),
        },
    }
}

pub fn examples() -> Vec<(&'static str, &'static str)> {
    vec![
        ("ìṣirò", r###"je dice = die(6)
tẹjade(expect(dice))
tẹjade(expect(dice + dice))
tẹjade(expect(weighted([1, 2, 3], [1, 2, 1])))
seed(7)
tẹjade(sample(die(100)))
"###),
        ("ipadabọ", r###"iṣẹ fib(n) {
  bi n < 2 {
    pada n
  }
  pada fib(n - 1) + fib(n - 2)
}
tẹjade(fib(10))
ayipada total = 0
fun i ninu iwọn(5) {
  total = total + i
}
tẹjade(total)
bi total > 5 {
  tẹjade("ok")
} bibẹẹkọ {
  tẹjade("no")
}
"###),
        ("faili", r###"je raw = ka("后端语言/示例/numbers.txt")
je parts = split(raw, "\n")
ayipada total = 0
fun line ninu parts {
  bi length(line) > 0 {
    total = total + num(line)
  }
}
tẹjade(total)
"###),
    ]
}

fn print_help() {
    println!("{} Browser — native self-drawn browser", LANGUAGE_NAME);
    println!();
    println!("Usage:");
    println!("  ./ayo-browser [browser] [--frontend FILE]   open the browser window");
    println!("  ./ayo-browser render --out FILE [--width N --height N] [--example N] [--keys TEXT] [--frontend FILE]");
    println!("                                    export the same frame as the window to a PPM file");
    println!("  ./ayo-browser frontend [FILE]     check an Àwòrán frontend");
    println!("  ./ayo-browser --help              show this help");
    println!();
    println!("The browser interface is described in 前端语言/示例/frontend.ayoui and evaluated");
    println!("by 前端语言/解释器/frontend.rs. The window and frame exporter are implemented in Rust");
    println!("with the system CoreGraphics, CoreText and AppKit frameworks only.");
}

fn frontend_option(args: &[String], command: &str) -> Result<Option<String>, String> {
    let mut path: Option<String> = None;
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "--frontend" {
            i += 1;
            if i >= args.len() {
                return Err(format!("{}: --frontend needs a .ayoui path", command));
            }
            path = Some(args[i].clone());
        } else {
            return Err(format!("{}: unknown option '{}'", command, args[i]));
        }
        i += 1;
    }
    Ok(path)
}

fn run_frontend(args: &[String]) -> i32 {
    if args.len() > 1 {
        eprintln!("usage: ./ayo-browser frontend [FILE]");
        return 2;
    }
    let path = args.get(0).map(String::as_str);
    match frontend::load(path) {
        Ok(ui) => {
            println!(
                "Àwòrán frontend OK: {} · layout {:?} · decor {:?} · {} commands · {} cheats · {} help lines",
                ui.title,
                ui.layout,
                ui.decor,
                ui.commands.all().len(),
                ui.cheats.len(),
                ui.help.lines.len()
            );
            0
        }
        Err(e) => {
            eprintln!("{}", e);
            1
        }
    }
}

fn run_render(args: &[String]) -> i32 {
    let mut out_path: Option<String> = None;
    let mut width = 1180usize;
    let mut height = 760usize;
    let mut example: Option<usize> = None;
    let mut keys = String::new();
    let mut frontend_path: Option<String> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("render: --out needs a path");
                    return 2;
                }
                out_path = Some(args[i].clone());
            }
            "--width" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("render: --width needs a number");
                    return 2;
                }
                match args[i].parse::<usize>() {
                    Ok(n) if n > 0 => width = n,
                    _ => {
                        eprintln!("render: invalid width '{}'", args[i]);
                        return 2;
                    }
                }
            }
            "--height" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("render: --height needs a number");
                    return 2;
                }
                match args[i].parse::<usize>() {
                    Ok(n) if n > 0 => height = n,
                    _ => {
                        eprintln!("render: invalid height '{}'", args[i]);
                        return 2;
                    }
                }
            }
            "--example" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("render: --example needs a number");
                    return 2;
                }
                match args[i].parse::<usize>() {
                    Ok(n) if n >= 1 => example = Some(n),
                    _ => {
                        eprintln!("render: invalid example '{}'", args[i]);
                        return 2;
                    }
                }
            }
            "--keys" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("render: --keys needs a value");
                    return 2;
                }
                keys = args[i].clone();
            }
            "--frontend" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("render: --frontend needs a path");
                    return 2;
                }
                frontend_path = Some(args[i].clone());
            }
            other => {
                eprintln!("render: unknown option '{}'", other);
                return 2;
            }
        }
        i += 1;
    }
    let out_path = match out_path {
        Some(p) => p,
        None => {
            eprintln!("render: --out is required");
            return 2;
        }
    };
    if let Err(e) = browser::render(&out_path, width, height, example, &keys, frontend_path.as_deref()) {
        eprintln!("render: {}", e);
        return 2;
    }
    0
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        process::exit(browser::launch(None));
    }
    let code = match args[1].as_str() {
        "--help" | "-h" | "help" => {
            print_help();
            0
        }
        "browser" => match frontend_option(&args[2..], "browser") {
            Ok(path) => browser::launch(path.as_deref()),
            Err(e) => {
                eprintln!("{}", e);
                2
            }
        },
        "render" => run_render(&args[2..]),
        "frontend" => run_frontend(&args[2..]),
        other => {
            eprintln!("unknown command '{}'", other);
            eprintln!("try: ./ayo-browser --help");
            2
        }
    };
    process::exit(code);
}
