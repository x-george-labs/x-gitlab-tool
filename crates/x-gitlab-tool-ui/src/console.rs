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

//! 控制台输出缓冲与流式行模型（最多保留 5000 行，带时间戳）。

use chrono::Local;

/// 控制台最多保留的行数。
pub const MAX_CONSOLE_LINES: usize = 5000;

/// 控制台行的来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleStream {
    Stdout,
    Stderr,
    Info,
}

/// 一行控制台输出。
#[derive(Debug, Clone)]
pub struct ConsoleLine {
    pub timestamp: String,
    pub stream: ConsoleStream,
    pub text: String,
}

impl ConsoleLine {
    fn timestamp_now() -> String {
        Local::now().format("%H:%M:%S%.3f").to_string()
    }

    pub fn new(stream: ConsoleStream, text: impl Into<String>) -> Self {
        Self {
            timestamp: Self::timestamp_now(),
            stream,
            text: text.into(),
        }
    }

    pub fn info(text: impl Into<String>) -> Self {
        Self::new(ConsoleStream::Info, text)
    }

    pub fn stdout(text: impl Into<String>) -> Self {
        Self::new(ConsoleStream::Stdout, text)
    }

    pub fn stderr(text: impl Into<String>) -> Self {
        Self::new(ConsoleStream::Stderr, text)
    }
}

/// 控制台缓冲区，超过上限时丢弃最早的行。
#[derive(Debug, Default)]
pub struct ConsoleBuffer {
    lines: Vec<ConsoleLine>,
}

impl ConsoleBuffer {
    pub fn push(&mut self, line: ConsoleLine) {
        if self.lines.len() >= MAX_CONSOLE_LINES {
            self.lines.remove(0);
        }
        self.lines.push(line);
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }

    pub fn lines(&self) -> &[ConsoleLine] {
        &self.lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_buffer_is_capped_at_5000() {
        let mut buffer = ConsoleBuffer::default();
        for index in 0..(MAX_CONSOLE_LINES + 5) {
            buffer.push(ConsoleLine::info(index.to_string()));
        }
        assert_eq!(buffer.lines().len(), MAX_CONSOLE_LINES);
        assert_eq!(buffer.lines()[0].text, "5");
    }

    #[test]
    fn lines_carry_timestamp() {
        let line = ConsoleLine::info("hello");
        assert!(!line.timestamp.is_empty());
    }

    #[test]
    fn clear_empties_buffer() {
        let mut buffer = ConsoleBuffer::default();
        buffer.push(ConsoleLine::info("a"));
        buffer.clear();
        assert!(buffer.lines().is_empty());
    }
}
