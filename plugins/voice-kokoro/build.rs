//! ONNX Runtime asks a Mac for its version with a function of Apple's compiler library. The studio has
//! it from other plug-ins; the tests of this one alone do not.
use std::process::Command;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    if let Ok(o) = Command::new("clang").arg("--print-resource-dir").output() {
        println!("cargo::rustc-link-arg={}/lib/darwin/libclang_rt.osx.a", String::from_utf8_lossy(&o.stdout).trim());
    }
}
