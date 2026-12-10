// Tạo file icon .ico từ src/icon_art.rs và nhúng vào ezclean.exe
// (để shortcut, taskbar, File Explorer hiện đúng icon ezClean).

include!("src/icon_art.rs");

fn main() {
    println!("cargo:rerun-if-changed=src/icon_art.rs");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let ico = out.join("ezclean.ico");
    std::fs::write(&ico, build_ico(&[16, 20, 24, 32, 40, 48, 64, 256])).unwrap();

    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico.to_str().unwrap());
    res.set("ProductName", "ezClean");
    res.set("FileDescription", "ezClean");
    res.set("CompanyName", "ezClean");
    // asInvoker: không để Windows tự đòi quyền Admin khi tên file có chữ "Setup".
    res.set_manifest(MANIFEST);
    if let Err(e) = res.compile() {
        println!("cargo:warning=Khong nhung duoc icon vao exe: {e}");
    }
}

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="ezClean" version="1.0.0.0"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </windowsSettings>
  </application>
</assembly>
"#;

/// Ghi file ICO gồm nhiều kích thước, mỗi ảnh là bitmap 32-bit BGRA.
fn build_ico(sizes: &[usize]) -> Vec<u8> {
    let mut images: Vec<Vec<u8>> = Vec::new();
    for &s in sizes {
        let rgba = icon_rgba(s);
        let mask_row = s.div_ceil(32) * 4;
        let mut b = Vec::new();
        b.extend(40u32.to_le_bytes());
        b.extend((s as i32).to_le_bytes());
        b.extend((2 * s as i32).to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(32u16.to_le_bytes());
        b.extend(0u32.to_le_bytes());
        b.extend(((s * s * 4 + mask_row * s) as u32).to_le_bytes());
        b.extend([0u8; 16]);
        for y in (0..s).rev() {
            for x in 0..s {
                let i = (y * s + x) * 4;
                b.extend([rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
            }
        }
        b.extend(std::iter::repeat_n(0u8, mask_row * s));
        images.push(b);
    }
    let mut out = Vec::new();
    out.extend(0u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend((sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len();
    for (i, &s) in sizes.iter().enumerate() {
        let dim = if s >= 256 { 0 } else { s as u8 };
        out.extend([dim, dim, 0, 0]);
        out.extend(1u16.to_le_bytes());
        out.extend(32u16.to_le_bytes());
        out.extend((images[i].len() as u32).to_le_bytes());
        out.extend((offset as u32).to_le_bytes());
        offset += images[i].len();
    }
    for img in images {
        out.extend(img);
    }
    out
}
