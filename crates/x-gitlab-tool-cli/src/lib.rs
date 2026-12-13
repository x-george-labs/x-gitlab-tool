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

//! x-gitlab-tool 核心库：配置、GitLab API、本地 git、workflow 与共享文案。
//! 视图层（CLI/GPUI）不在此库内，避免核心依赖 UI 框架。

pub mod config;
pub mod i18n;
pub mod service;
pub mod workflow;
