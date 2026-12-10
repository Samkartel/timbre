//! Embarque l'icone et les informations de version dans l'exe Windows.
//! Si l'outil de ressources manque, on continue sans : le build ne casse jamais.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/timbre.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let rc_path = out_dir.join("timbre.rc");
    let rc = r#"1 ICON "assets/timbre.ico"
1 VERSIONINFO
FILEVERSION 0,1,0,0
PRODUCTVERSION 0,1,0,0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Samkartel"
      VALUE "FileDescription", "Timbre - codes QR et planches d'etiquettes"
      VALUE "FileVersion", "0.1.0"
      VALUE "InternalName", "timbre"
      VALUE "LegalCopyright", "MIT - 2026 Samkartel"
      VALUE "OriginalFilename", "Timbre.exe"
      VALUE "ProductName", "Timbre"
      VALUE "ProductVersion", "0.1.0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#;
    if std::fs::write(&rc_path, rc).is_err() {
        return;
    }

    let compiled = out_dir.join("timbre_res.o");
    let windres = Command::new("windres")
        .args([
            "-i".to_string(),
            rc_path.display().to_string(),
            "-o".to_string(),
            compiled.display().to_string(),
            "-O".to_string(),
            "coff".to_string(),
        ])
        .status();

    let produced = if matches!(windres, Ok(s) if s.success()) {
        Some(compiled)
    } else {
        let res = out_dir.join("timbre_res.res");
        let rc_exe = Command::new("rc")
            .args([
                "/nologo".to_string(),
                "/fo".to_string(),
                res.display().to_string(),
                rc_path.display().to_string(),
            ])
            .status();
        match rc_exe {
            Ok(s) if s.success() => Some(res),
            _ => None,
        }
    };

    match produced {
        Some(path) => println!("cargo:rustc-link-arg={}", path.display()),
        None => println!("cargo:warning=icone non embarquee (windres/rc introuvable)"),
    }
}
