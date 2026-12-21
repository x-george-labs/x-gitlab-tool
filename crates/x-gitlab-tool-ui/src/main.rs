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

//! x-gitlab-tool 桌面端入口。
//!
//! AI 协作计划、规格与实施记录统一存放于 `docs/ai/`（见 `docs/ai/README.md`；
//! 实现笔记见 `docs/ai/impl/x-gitlab-tool-ui-notes.md`）。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod app;
mod console;
mod db;
mod error;
mod gitlab;
mod i18n;
mod local;
mod operations;
mod progress;
mod runtime;
mod selection;
mod state;
mod theme;
mod ui;

fn main() {
    app::run();
}
