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

//! 业务编排层：唯一同时组合 GitLab API 与本地 git 的模块。
//!
//! 视图层（CLI/GPUI）只调用这里的 `init` / `update`，不直接拼装
//! `service::api` 与 `service::git`，从而让两个服务模块保持互不依赖。

pub mod clone_projects;
pub mod error;
pub mod exec;
pub mod fork;
pub mod init;
pub mod model;
pub mod repos;
pub mod update;
pub mod webhook;

pub use clone_projects::clone_projects;
pub use error::WorkflowError;
pub use exec::exec;
pub use fork::fork;
pub use init::init;
pub use model::{
    BranchOutcome, CheckoutOutcome, CheckoutRepoOutcome, CheckoutRequest, CloneOutcome,
    CloneRequest, CommitIdentityFailure, ExecOutcome, ExecRepoOutcome, ExecReposOutcome,
    ExecReposRequest, ExecRequest, ForkFailure, ForkOutcome, ForkRequest, InitOutcome, InitRequest,
    RepoFailure, RepoOutcome, RepoSelection, SetCommitIdentityOutcome, SetCommitIdentityRequest,
    UpdateOutcome, UpdateReposOutcome, UpdateReposRequest, UpdateRequest,
};
pub use repos::{checkout_repos, exec_repos, set_commit_identities, update_repos};
pub use update::update;
pub use webhook::{SetWebhookOutcome, SetWebhookRequest, WebhookFailure, set_webhooks};
