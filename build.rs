use std::env;
use std::fs;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    // 把应用图标嵌入 Windows 二进制：任务栏、资源管理器与托盘都能显示 logo。
    embed_resource::compile(&icon_rc_for_current_build(), embed_resource::NONE)
        .manifest_required()
        .expect("无法将应用图标嵌入 Windows 二进制");
}

/// 交叉编译（如 Linux 上编译 x86_64-pc-windows-msvc）时，embed-resource 会把
/// llvm-rc 的工作目录切到 .rc 文件所在目录，`assets/icon.rc` 里相对工程根的
/// 图标路径会解析错位；此时生成一份以绝对路径引用图标的 .rc 副本供其使用。
/// 本机（Windows 原生）构建仍使用原 `assets/icon.rc`，行为不变。
fn icon_rc_for_current_build() -> String {
    let host = env::var("HOST").unwrap_or_default();
    let target = env::var("TARGET").unwrap_or_default();
    if host == target || !target.ends_with("-windows-msvc") {
        return "assets/icon.rc".to_string();
    }
    let out_dir = env::var("OUT_DIR").expect("未设置 OUT_DIR");
    let icon = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icon.ico");
    let rc_path = Path::new(&out_dir).join("icon-cross.rc");
    let content = format!("1 ICON \"{}\"\n", icon.to_string_lossy().replace('\\', "/"));
    fs::write(&rc_path, content).expect("无法生成 icon-cross.rc");
    rc_path.to_string_lossy().into_owned()
}
