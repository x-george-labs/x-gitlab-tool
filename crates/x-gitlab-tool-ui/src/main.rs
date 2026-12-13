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
//! 本 crate 目前只搭建分层框架，尚未实现 GPUI 业务逻辑。
//! 实现计划见 `docs/superpowers/plans/2026-12-08-gpui-app.md`，
//! 设计说明见 `docs/superpowers/specs/2026-12-08-gpui-app-design.md`。

#![allow(dead_code)]

mod app;
mod console;
mod db;
mod error;
mod gitlab;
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
