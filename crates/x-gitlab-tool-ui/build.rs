// SPDX-License-Identifier: BUSL-1.1
// Copyright (C) 2026 x-george <work.george@outlook.com>
//
// This file is part of x-gitlab-tool.
//
// Use of this software is governed by the Business Source License 1.1
// included in the LICENSE file and at https://mariadb.com/bsl11.
//
// Change Date: 2030-12-13
//
// On the date above, in accordance with the Business Source License,
// use of this software will be governed by the GNU Affero General Public License
// version 3.0 or later.
//
// See LICENSE, LICENSING.md, and LICENSE-COMMERCIAL.md for details.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icons/icon.ico");

    #[cfg(windows)]
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_windows_icon();
    }
}

#[cfg(windows)]
fn embed_windows_icon() {
    use std::path::PathBuf;

    let manifest_dir = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is not set"),
    );
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR is not set"));
    let icon_path = manifest_dir.join("assets").join("icons").join("icon.ico");
    assert!(
        icon_path.is_file(),
        "Windows icon file not found: {}",
        icon_path.display()
    );

    // 使用正斜杠绝对路径，避免 MSVC rc.exe / windres 相对工作目录解析差异。
    let icon_str = icon_path
        .to_string_lossy()
        .replace('\\', "/")
        .replace('"', "\\\"");
    let rc_path = out_dir.join("app-icon.rc");
    // 资源 ID 1 是 Windows Explorer 与 GPUI（LoadImageW(PCWSTR(1))）默认读取的主应用图标。
    let rc_content = format!("1 ICON \"{icon_str}\"\n");
    std::fs::write(&rc_path, rc_content).expect("write generated app-icon.rc");

    embed_resource::compile_for(&rc_path, ["x-gitlab-tool-ui"], embed_resource::NONE)
        .manifest_required()
        .expect("compile Windows icon resource");
}
