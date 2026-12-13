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

//! 纯选择集逻辑：只保存仓库 id，不依赖文件系统、网络或 UI。

use std::collections::BTreeSet;

/// 三态复选框状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupCheckState {
    Unchecked,
    Checked,
    Indeterminate,
}

/// 仓库选择集。
#[derive(Debug, Default, Clone)]
pub struct SelectionState {
    selected: BTreeSet<String>,
}

impl SelectionState {
    pub fn clear(&mut self) {
        self.selected.clear();
    }

    pub fn toggle_repo(&mut self, repo_id: &str, checked: bool) {
        if checked {
            self.selected.insert(repo_id.to_string());
        } else {
            self.selected.remove(repo_id);
        }
    }

    pub fn toggle_group(&mut self, descendant_repo_ids: &[String], checked: bool) {
        for repo_id in descendant_repo_ids {
            self.toggle_repo(repo_id, checked);
        }
    }

    pub fn is_repo_checked(&self, repo_id: &str) -> bool {
        self.selected.contains(repo_id)
    }

    pub fn group_state(&self, descendant_repo_ids: &[String]) -> GroupCheckState {
        if descendant_repo_ids.is_empty() {
            return GroupCheckState::Unchecked;
        }
        let checked = descendant_repo_ids
            .iter()
            .filter(|repo_id| self.selected.contains(*repo_id))
            .count();
        if checked == 0 {
            GroupCheckState::Unchecked
        } else if checked == descendant_repo_ids.len() {
            GroupCheckState::Checked
        } else {
            GroupCheckState::Indeterminate
        }
    }

    pub fn selected_count(&self) -> usize {
        self.selected.len()
    }

    pub fn selected_ids(&self) -> Vec<String> {
        self.selected.iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_state_is_checked_indeterminate_or_unchecked() {
        let mut state = SelectionState::default();
        let group = ["a".to_string(), "b".to_string()];
        assert_eq!(state.group_state(&group), GroupCheckState::Unchecked);
        state.toggle_repo("a", true);
        assert_eq!(state.group_state(&group), GroupCheckState::Indeterminate);
        state.toggle_group(&group, true);
        assert_eq!(state.group_state(&group), GroupCheckState::Checked);
        state.toggle_group(&group, false);
        assert_eq!(state.group_state(&group), GroupCheckState::Unchecked);
    }

    #[test]
    fn tracks_counts_and_ids() {
        let mut state = SelectionState::default();
        state.toggle_repo("r1", true);
        state.toggle_repo("r2", true);
        state.toggle_repo("r1", false);
        assert_eq!(state.selected_count(), 1);
        assert_eq!(state.selected_ids(), vec!["r2".to_string()]);
        assert!(state.is_repo_checked("r2"));
    }
}
