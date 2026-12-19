// SPDX-License-Identifier: MIT
#[cfg(not(feature = "librime"))]
fn main() {}

#[cfg(feature = "librime")]
fn main() {
    let target = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    let key = match target.as_str() {
        "windows" => "CP_WIN_INCLUDE",
        "linux" => {
            println!("cargo:rustc-link-lib=dl");
            "CP_INCLUDE"
        }
        _ => panic!("未验证的宿主 / Untested target"),
    };
    let inc = std::path::PathBuf::from(
        std::env::var_os(key).expect("需要 Rime 头文件目录 / Rime headers required"),
    );
    println!("cargo:rerun-if-env-changed={key}");
    println!("cargo:rerun-if-changed=src/bridge.c");
    println!(
        "cargo:rerun-if-changed={}",
        inc.join("rime_api.h").display()
    );
    cc::Build::new()
        .file("src/bridge.c")
        .include(inc)
        .warnings(true)
        .warnings_into_errors(true)
        .compile("ime_bridge");
}
