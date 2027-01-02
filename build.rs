use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-env-changed=NUFRAME_REQUIRE_RESOURCES");
    println!("cargo:rerun-if-env-changed=PATH");
    println!("cargo:rerun-if-env-changed=ProgramFiles(x86)");
    println!("cargo:rerun-if-env-changed=ProgramFiles");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    if let Err(err) = embed_windows_resources() {
        if env::var("NUFRAME_REQUIRE_RESOURCES").as_deref() == Ok("1") {
            panic!("Required Windows resource embedding failed: {err}");
        }
        println!("cargo:warning=Skipping Windows resource embedding: {err}");
    }
}

fn embed_windows_resources() -> Result<(), String> {
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").map_err(|e| format!("manifest dir: {e}"))?);
    let out_dir = PathBuf::from(env::var("OUT_DIR").map_err(|e| format!("OUT_DIR: {e}"))?);
    let icon_path = manifest_dir.join("assets").join("icon.ico");
    if !icon_path.is_file() {
        return Err(format!("missing icon at {}", icon_path.display()));
    }

    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let major = env::var("CARGO_PKG_VERSION_MAJOR").unwrap_or_else(|_| "0".into());
    let minor = env::var("CARGO_PKG_VERSION_MINOR").unwrap_or_else(|_| "0".into());
    let patch = env::var("CARGO_PKG_VERSION_PATCH").unwrap_or_else(|_| "0".into());
    let icon_rc = icon_path
        .to_string_lossy()
        .replace('\\', "/")
        .replace('"', "\"\"");

    let rc_content = format!(
        r#"1 ICON "{icon_rc}"

1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "CompanyName", "RustedNewfie\0"
            VALUE "FileDescription", "Nuframe - Comic Optimizer\0"
            VALUE "FileVersion", "{major}.{minor}.{patch}.0\0"
            VALUE "InternalName", "nuframe-comic-optimizer\0"
            VALUE "LegalCopyright", "MIT License - RustedNewfie\0"
            VALUE "OriginalFilename", "nuframe-comic-optimizer.exe\0"
            VALUE "ProductName", "Nuframe - Comic Optimizer\0"
            VALUE "ProductVersion", "{version}\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
    );

    let rc_path = out_dir.join("nuframe.rc");
    fs::write(&rc_path, rc_content).map_err(|e| format!("write nuframe.rc: {e}"))?;

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();

    if target_env == "gnu" {
        let out_obj = out_dir.join("nuframe_res.o");
        let windres = find_in_path("windres")
            .or_else(|| find_in_path("windres.exe"))
            .ok_or_else(|| "windres not found in PATH".to_string())?;
        let mut cmd = Command::new(windres);
        cmd.arg("-i").arg(&rc_path).arg("-o").arg(&out_obj);
        run_resource_tool("windres", &mut cmd)?;
        println!(
            "cargo:rustc-link-arg-bin=nuframe-comic-optimizer={}",
            out_obj.display()
        );
        return Ok(());
    }

    let rc_exe = find_rc_exe(&target_arch)
        .ok_or_else(|| "rc.exe not found in PATH or Windows Kits".to_string())?;
    let out_res = out_dir.join("nuframe.res");
    let mut cmd = Command::new(rc_exe);
    cmd.arg("/nologo").arg("/fo").arg(&out_res).arg(&rc_path);
    run_resource_tool("rc.exe", &mut cmd)?;
    println!(
        "cargo:rustc-link-arg-bin=nuframe-comic-optimizer={}",
        out_res.display()
    );
    Ok(())
}

fn run_resource_tool(tool_name: &str, cmd: &mut Command) -> Result<(), String> {
    let output = cmd.output().map_err(|e| format!("run {tool_name}: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let detail = if stderr.is_empty() {
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        } else {
            stderr
        };
        if detail.is_empty() {
            return Err(format!("{tool_name} exited with {}", output.status));
        }
        return Err(format!(
            "{tool_name} exited with {}: {detail}",
            output.status
        ));
    }
    Ok(())
}

fn find_in_path(exe: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        if !dir.is_absolute() {
            continue;
        }
        let candidate = dir.join(exe);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn find_rc_exe(target_arch: &str) -> Option<PathBuf> {
    if let Some(p) = find_in_path("rc.exe") {
        return Some(p);
    }
    let sdk_arch = match target_arch {
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => "x64",
    };
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        let Some(root) = env::var_os(var) else {
            continue;
        };
        let bin_dir = Path::new(&root).join("Windows Kits").join("10").join("bin");
        let Ok(entries) = fs::read_dir(bin_dir) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_dir())
            .collect();
        versions.sort_by(|a, b| {
            let va = parse_sdk_version(a);
            let vb = parse_sdk_version(b);
            match (va, vb) {
                (Some(pa), Some(pb)) => pb.cmp(&pa).then_with(|| b.cmp(a)),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => b.cmp(a),
            }
        });
        for ver_dir in versions {
            let candidate = ver_dir.join(sdk_arch).join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn parse_sdk_version(path: &Path) -> Option<Vec<u32>> {
    let name = path.file_name()?.to_str()?;
    name.split('.')
        .map(|part| part.parse::<u32>().ok())
        .collect()
}
