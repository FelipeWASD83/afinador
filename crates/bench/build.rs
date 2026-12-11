use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=../app/afinador.manifest");
    println!("cargo:rerun-if-changed=../../icon/icon.ico");
    println!("cargo:rerun-if-changed=src/scene.wgsl");
    // the version block follows Cargo.toml: install.ps1 reads the version of the exe from it (ProductVersion)
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let ver = std::env::var("CARGO_PKG_VERSION").unwrap();
    let nums: Vec<u16> = ver.split('.').map(|n| n.parse().unwrap_or(0)).chain(std::iter::repeat(0)).take(4).collect();
    let comma = nums.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",");
    let esc = |p: PathBuf| p.to_string_lossy().replace('\\', "\\\\");
    let rc = format!(
        r#"1 ICON "{icon}"
1 24 "{manifest}"
1 VERSIONINFO
FILEVERSION {comma}
PRODUCTVERSION {comma}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Felipe"
      VALUE "FileDescription", "Afinador benchmark"
      VALUE "FileVersion", "{ver}"
      VALUE "InternalName", "afinador-bench"
      VALUE "OriginalFilename", "afinador-bench.exe"
      VALUE "ProductName", "Afinador"
      VALUE "ProductVersion", "{ver}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
        icon = esc(dir.join("../../icon/icon.ico")),
        manifest = esc(dir.join("../app/afinador.manifest")),
    );
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("afinador.rc");
    std::fs::write(&out, rc).unwrap();
    embed_resource::compile(&out, embed_resource::NONE).manifest_optional().unwrap();
}
