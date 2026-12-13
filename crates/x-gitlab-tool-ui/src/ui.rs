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

//! GPUI 视图层：唯一依赖 `gpui-kit` 的层，只负责渲染与转成请求。
//!
//! 布局：顶部应用栏 64px，主体为左侧 440px 项目卡片 + 右侧弹性操作卡片，
//! 底部执行日志卡片默认 210px 且可拖拽调整。

pub const TOOLBAR_HEIGHT: f32 = 52.0;

pub mod components;
pub mod confirm;
pub mod console;
pub mod operation_panel;
pub mod profiles;
pub mod toolbar;
pub mod tree;
