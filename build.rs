use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=GridDesk.ico");
    println!("cargo:rerun-if-changed=preview.rc");
    if env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() != "windows" {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for bin in ["griddesk", "griddesk-cli"] {
        let res = out.join(format!("{bin}.res"));
        let mut cmd = Command::new("rc.exe");
        cmd.arg("/nologo");
        if bin == "griddesk-cli" {
            cmd.arg("/d").arg("CONSOLE_TOOL");
        }
        match cmd.arg("/fo").arg(&res).arg("preview.rc").status() {
            Ok(ok) if ok.success() => println!("cargo:rustc-link-arg-bin={bin}={}", res.display()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                println!("cargo:warning=rc.exe missing, building without executable icon");
                break;
            }
            _ => panic!("Windows resource compilation failed"),
        }
    }
}
