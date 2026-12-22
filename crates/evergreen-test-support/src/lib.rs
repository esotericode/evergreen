// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared by live tests that need binaries from other workspace packages.
pub mod keyboard;
pub mod pointer;

use std::{
    collections::HashMap,
    path::PathBuf,
    process::{Command, Stdio},
};

// CARGO_BIN_EXE only covers the current package. Ask Cargo to check every
// needed binary, including on direct test runs, and use its actual paths.
pub fn build<const N: usize>(names: [&str; N]) -> [PathBuf; N] {
    build_targets(names, &names, None)
}

pub fn build_example(package: &str, name: &str) -> PathBuf {
    let [example] = build_targets([name], &[package], Some(name));
    example
}

fn build_targets<const N: usize>(
    names: [&str; N],
    packages: &[&str],
    example: Option<&str>,
) -> [PathBuf; N] {
    // A shared target directory can reuse a helper compiled in a different
    // checkout. Cargo sets the calling test package's directory at runtime.
    // Keep the compiled path for a standalone invocation without Cargo.
    let package =
        std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_else(|| env!("CARGO_MANIFEST_DIR").into());
    let mut build = Command::new(env!("CARGO"));
    build
        .current_dir(package)
        .args([
            "build",
            "--locked",
            "--message-format=json-render-diagnostics",
        ])
        .stderr(Stdio::inherit());
    for &package in packages {
        build.args(["-p", package]);
    }
    if let Some(name) = example {
        build.args(["--example", name]);
    }
    if !cfg!(debug_assertions) {
        build.arg("--release");
    }
    let result = build.output().expect("cannot run Cargo for live tests");
    assert!(result.status.success(), "live test build failed");
    let mut binaries = HashMap::new();
    for line in result
        .stdout
        .split(|&b| b == b'\n')
        .filter(|l| !l.is_empty())
    {
        let event: serde_json::Value = serde_json::from_slice(line).expect("invalid Cargo message");
        if event["reason"] == "compiler-artifact"
            && let (Some(name), Some(path)) = (
                event["target"]["name"].as_str(),
                event["executable"].as_str(),
            )
        {
            binaries.insert(name.to_owned(), PathBuf::from(path));
        }
    }
    names.map(|name| {
        binaries
            .remove(name)
            .unwrap_or_else(|| panic!("Cargo did not report {name}"))
    })
}
