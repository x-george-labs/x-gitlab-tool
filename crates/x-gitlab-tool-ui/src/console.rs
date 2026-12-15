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

//! 控制台输出缓冲与流式行模型（最多保留 5000 行，带时间戳）及大文本导出辅助。

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use chrono::Local;

/// 控制台最多保留的行数。
pub const MAX_CONSOLE_LINES: usize = 5000;

/// 允许直接写入系统剪贴板的最大字节数（64 KiB）。
///
/// 超过该阈值时，Windows/macOS 同步剪贴板写入（及系统剪贴板历史监听）
/// 容易阻塞 UI 线程导致应用卡死，改为弹窗导出为 `.txt` 文件。
pub const CLIPBOARD_MAX_BYTES: usize = 64 * 1024;

/// 判断待复制文本是否超过剪贴板安全阈值。
pub fn exceeds_clipboard_limit(byte_len: usize) -> bool {
    byte_len > CLIPBOARD_MAX_BYTES
}

/// 若用户保存路径未填写扩展名，则自动补全 `.txt`。
pub fn ensure_txt_extension(mut path: PathBuf) -> PathBuf {
    if path.extension().is_none() {
        path.set_extension("txt");
    }
    path
}

/// 格式化人类可读的字节大小。
pub fn format_byte_size(bytes: usize) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= MB {
        format!("{:.2} MB", bytes as f64 / MB)
    } else if bytes as f64 >= KB {
        format!("{:.1} KB", bytes as f64 / KB)
    } else {
        format!("{bytes} B")
    }
}

/// 生成默认的导出文件名。
pub fn default_export_filename() -> String {
    format!(
        "x-gitlab-tool-console-{}.txt",
        Local::now().format("%Y%m%d-%H%M%S")
    )
}

/// 选择保存文件弹窗的默认目录（优先桌面，其次用户主目录，最后当前目录）。
pub fn default_export_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    if let Some(home) = home {
        let desktop = home.join("Desktop");
        if desktop.is_dir() {
            return desktop;
        }
        if home.is_dir() {
            return home;
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// 将完整文本写入目标 `.txt` 文件（适合在后台线程调用）。
pub fn write_text_to_file(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text)
}

/// 两次操作日志之间的纯文本分隔线（用于复制/导出）。
pub const OPERATION_SEPARATOR: &str = "────────────────────────────────────────";

/// 流式将控制台行写入目标 `.txt` 文件，避免在内存中构造超大整串。
pub fn write_lines_to_file(path: &Path, lines: &[ConsoleLine]) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let file = File::create(path)?;
    let mut writer = BufWriter::new(file);
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            writer.write_all(b"\n")?;
        }
        if line.stream == ConsoleStream::Separator {
            writer.write_all(line.text.as_bytes())?;
        } else {
            write!(writer, "[{}] {}", line.timestamp, line.text)?;
        }
    }
    writer.flush()
}

/// 控制台行的来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleStream {
    Stdout,
    Stderr,
    Info,
    Separator,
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

    pub fn separator() -> Self {
        Self {
            timestamp: String::new(),
            stream: ConsoleStream::Separator,
            text: OPERATION_SEPARATOR.to_string(),
        }
    }

    pub fn formatted(&self) -> String {
        if self.stream == ConsoleStream::Separator {
            self.text.clone()
        } else {
            format!("[{}] {}", self.timestamp, self.text)
        }
    }

    pub fn formatted_len(&self) -> usize {
        if self.stream == ConsoleStream::Separator {
            self.text.len()
        } else {
            // "[" + timestamp + "] " + text
            self.timestamp.len() + self.text.len() + 3
        }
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

    /// 在已有日志后插入一条操作分隔符（空控制台或末尾已是分隔符时不重复插入）。
    pub fn push_operation_separator(&mut self) {
        let should_push = self
            .lines
            .last()
            .is_some_and(|line| line.stream != ConsoleStream::Separator);
        if should_push {
            self.push(ConsoleLine::separator());
        }
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }

    pub fn lines(&self) -> &[ConsoleLine] {
        &self.lines
    }

    /// 计算所有日志格式化后的总字节数（零内存分配）。
    pub fn total_formatted_bytes(&self) -> usize {
        if self.lines.is_empty() {
            return 0;
        }
        let body: usize = self.lines.iter().map(ConsoleLine::formatted_len).sum();
        body + (self.lines.len() - 1)
    }

    /// 将全部控制台行格式化为单字符串（仅用于未超过剪贴板上限的文本）。
    pub fn format_all(&self) -> String {
        let mut out = String::with_capacity(self.total_formatted_bytes());
        for (index, line) in self.lines.iter().enumerate() {
            if index > 0 {
                out.push('\n');
            }
            if line.stream == ConsoleStream::Separator {
                out.push_str(&line.text);
            } else {
                out.push('[');
                out.push_str(&line.timestamp);
                out.push_str("] ");
                out.push_str(&line.text);
            }
        }
        out
    }

    /// 克隆一份行快照，交由后台线程流式写出 `.txt`。
    pub fn snapshot_lines(&self) -> Vec<ConsoleLine> {
        self.lines.clone()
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

    #[test]
    fn total_formatted_bytes_matches_format_all_length() {
        let mut buffer = ConsoleBuffer::default();
        assert_eq!(buffer.total_formatted_bytes(), 0);
        buffer.push(ConsoleLine::info("first line"));
        buffer.push(ConsoleLine::stderr("第二行日志"));
        let formatted = buffer.format_all();
        assert_eq!(buffer.total_formatted_bytes(), formatted.len());
    }

    #[test]
    fn clipboard_limit_detects_oversized_text() {
        assert!(!exceeds_clipboard_limit(CLIPBOARD_MAX_BYTES));
        assert!(exceeds_clipboard_limit(CLIPBOARD_MAX_BYTES + 1));
    }

    #[test]
    fn ensure_txt_extension_appends_only_when_missing() {
        assert_eq!(
            ensure_txt_extension(PathBuf::from("/tmp/console-log")),
            PathBuf::from("/tmp/console-log.txt")
        );
        assert_eq!(
            ensure_txt_extension(PathBuf::from("/tmp/console-log.txt")),
            PathBuf::from("/tmp/console-log.txt")
        );
        assert_eq!(
            ensure_txt_extension(PathBuf::from("/tmp/console-log.log")),
            PathBuf::from("/tmp/console-log.log")
        );
    }

    #[test]
    fn operation_separator_is_inserted_only_between_runs() {
        let mut buffer = ConsoleBuffer::default();
        buffer.push_operation_separator();
        assert!(buffer.lines().is_empty());

        buffer.push(ConsoleLine::info("first run"));
        buffer.push_operation_separator();
        buffer.push_operation_separator();
        buffer.push(ConsoleLine::info("second run"));

        assert_eq!(buffer.lines().len(), 3);
        assert_eq!(buffer.lines()[1].stream, ConsoleStream::Separator);
        assert_eq!(buffer.total_formatted_bytes(), buffer.format_all().len());
    }

    #[test]
    fn write_lines_to_file_matches_format_all() {
        let mut buffer = ConsoleBuffer::default();
        buffer.push(ConsoleLine::info("alpha"));
        buffer.push(ConsoleLine::stdout("beta 中文"));
        let expected = buffer.format_all();

        let dir = std::env::temp_dir().join(format!(
            "x-gitlab-tool-console-test-{}",
            std::process::id()
        ));
        let path = dir.join("export.txt");
        write_lines_to_file(&path, buffer.lines()).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert_eq!(written, expected);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
