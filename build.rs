use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_sdk_tool(name: &str) -> Option<PathBuf> {
    if let Ok(output) = Command::new("where").arg(name).output() {
        if output.status.success() {
            let s = String::from_utf8_lossy(&output.stdout);
            if let Some(line) = s.lines().next() {
                let p = PathBuf::from(line.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if kits_bin.exists() {
        let mut versions: Vec<PathBuf> = std::fs::read_dir(kits_bin)
            .ok()?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.join("x64").join(name).exists())
            .collect();
        versions.sort();
        if let Some(last) = versions.pop() {
            return Some(last.join("x64").join(name));
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/app.rc");
    for shader in [
        "src/shaders/common.hlsl",
        "src/shaders/sprites.hlsl",
        "src/shaders/residents.hlsl",
        "src/shaders/fireworks.hlsl",
        "src/shaders/label.hlsl",
    ] {
        println!("cargo:rerun-if-changed={shader}");
    }

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let rc = find_sdk_tool("rc.exe").expect("rc.exe not found in PATH or Windows Kits");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR missing"));
    let res_path = out_dir.join("app.res");
    let rc_path = PathBuf::from("assets").join("app.rc");

    let status = Command::new(&rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_path)
        .arg(&rc_path)
        .status()
        .expect("Failed to run rc.exe");
    assert!(status.success(), "rc.exe failed with status: {status}");

    println!("cargo:rustc-link-arg-bins={}", res_path.display());

    // Offline compile all 12 HLSL shaders in parallel to avoid slow runtime D3DCompile.
    let fxc = find_sdk_tool("fxc.exe").expect("fxc.exe not found in PATH or Windows Kits");
    let shaders = [
        ("flake_vs.cso", "src/shaders/common.hlsl", "flakeV", "vs_5_0"),
        ("flake_ps.cso", "src/shaders/common.hlsl", "flakeF", "ps_5_0"),
        ("pile_vs.cso", "src/shaders/common.hlsl", "pileV", "vs_5_0"),
        ("pile_ps.cso", "src/shaders/common.hlsl", "pileF", "ps_5_0"),
        ("sprite_vs.cso", "src/shaders/sprites.hlsl", "spriteV", "vs_5_0"),
        ("sprite_ps.cso", "src/shaders/sprites.hlsl", "spriteF", "ps_5_0"),
        ("fig_vs.cso", "src/shaders/residents.hlsl", "figV", "vs_5_0"),
        ("fig_ps.cso", "src/shaders/residents.hlsl", "figF", "ps_5_0"),
        ("star_vs.cso", "src/shaders/fireworks.hlsl", "starV", "vs_5_0"),
        ("star_ps.cso", "src/shaders/fireworks.hlsl", "starF", "ps_5_0"),
        ("label_vs.cso", "src/shaders/label.hlsl", "labelV", "vs_5_0"),
        ("label_ps.cso", "src/shaders/label.hlsl", "labelF", "ps_5_0"),
    ];

    std::thread::scope(|s| {
        let handles: Vec<_> = shaders
            .iter()
            .map(|&(cso, src, entry, target)| {
                let fxc = &fxc;
                let out_path = out_dir.join(cso);
                s.spawn(move || {
                    let output = Command::new(fxc)
                        .arg("/nologo")
                        .arg("/O1")
                        .arg("/T")
                        .arg(target)
                        .arg("/E")
                        .arg(entry)
                        .arg("/Fo")
                        .arg(&out_path)
                        .arg(src)
                        .output()
                        .unwrap_or_else(|e| panic!("Failed to run fxc.exe for {cso}: {e}"));
                    if !output.status.success() {
                        let stdout = String::from_utf8_lossy(&output.stdout);
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        panic!("fxc.exe failed for {cso} ({src}::{entry}):\n{stdout}\n{stderr}");
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().expect("Shader compiler thread panicked");
        }
    });
}
