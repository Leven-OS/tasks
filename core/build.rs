// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
fn main() {
    cxx_build::bridge("src/lib.rs").std("c++20").compile("leven-jobs-most");
    println!("cargo:rerun-if-changed=src/lib.rs");
}
