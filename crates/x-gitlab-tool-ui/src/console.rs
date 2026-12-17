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
use std::ops::Range;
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

/// 控制台行的语义级别/来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleStream {
    /// 普通命令标准输出（深灰正文色）。
    Stdout,
    /// 执行失败 / 错误提示（红色）。
    Stderr,
    /// 普通关键信息（蓝色）。
    Info,
    /// 提醒 / 警告类关键信息（黄色）。
    Warning,
    /// 执行成功提示（绿色）。
    Success,
    /// 两次操作日志之间的分隔线。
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

    pub fn warning(text: impl Into<String>) -> Self {
        Self::new(ConsoleStream::Warning, text)
    }

    pub fn success(text: impl Into<String>) -> Self {
        Self::new(ConsoleStream::Success, text)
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

/// 控制台搜索命中的位置：所在行下标与格式化文本中的 UTF-8 字节范围。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleSearchMatch {
    pub line_index: usize,
    pub byte_range: Range<usize>,
}

/// 估算等宽字体下的显示列宽（ASCII 计 1 列，中日韩/全角字符计 2 列），
/// 用于非折行模式横向精准定位与超长折行子行定位。
pub fn display_columns(text: &str) -> usize {
    text.chars()
        .map(|ch| {
            let code = ch as u32;
            let wide = (0x1100..=0x115F).contains(&code)
                || (0x2E80..=0xA4CF).contains(&code)
                || (0xAC00..=0xD7A3).contains(&code)
                || (0xF900..=0xFAFF).contains(&code)
                || (0xFE10..=0xFE6F).contains(&code)
                || (0xFF00..=0xFF60).contains(&code)
                || (0xFFE0..=0xFFE6).contains(&code)
                || (0x20000..=0x3FFFD).contains(&code);
            if wide { 2 } else { 1 }
        })
        .sum()
}

/// 在 `text` 中按不区分大小写的方式查找所有非重叠匹配，返回原始 `text` 中合法的 UTF-8 字节范围。
pub fn find_match_ranges(text: &str, query: &str) -> Vec<Range<usize>> {
    let trimmed = query.trim();
    if trimmed.is_empty() || text.is_empty() {
        return Vec::new();
    }
    let needle: Vec<char> = trimmed.chars().flat_map(char::to_lowercase).collect();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut lowered: Vec<(char, usize, usize)> = Vec::with_capacity(text.len());
    for (byte_start, ch) in text.char_indices() {
        let byte_end = byte_start + ch.len_utf8();
        for lower in ch.to_lowercase() {
            lowered.push((lower, byte_start, byte_end));
        }
    }
    if lowered.len() < needle.len() {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let mut idx = 0;
    let limit = lowered.len() - needle.len();
    while idx <= limit {
        let matched = needle
            .iter()
            .enumerate()
            .all(|(offset, ch)| lowered[idx + offset].0 == *ch);
        if matched {
            let start = lowered[idx].1;
            let end = lowered[idx + needle.len() - 1].2;
            ranges.push(start..end);
            idx += needle.len();
        } else {
            idx += 1;
        }
    }
    ranges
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

    /// 按关键词（不区分大小写）查找所有命中位置（含行下标与行内字节范围），跳过分隔线。
    pub fn search_matches(&self, query: &str) -> Vec<ConsoleSearchMatch> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        let mut matches = Vec::new();
        for (line_index, line) in self.lines.iter().enumerate() {
            if line.stream == ConsoleStream::Separator {
                continue;
            }
            let formatted = line.formatted();
            for byte_range in find_match_ranges(&formatted, trimmed) {
                matches.push(ConsoleSearchMatch {
                    line_index,
                    byte_range,
                });
            }
        }
        matches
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

    #[test]
    fn search_matches_finds_multiple_occurrences_case_insensitively_and_skips_separators() {
        let mut buffer = ConsoleBuffer::default();
        buffer.push(ConsoleLine::info("开始执行: 更新"));
        buffer.push(ConsoleLine::success("✓ 更新成功: repo-A -> REPO-a (main)"));
        buffer.push(ConsoleLine::stderr("✗ 更新失败: repo-B (main) - timeout"));
        buffer.push_operation_separator();
        buffer.push(ConsoleLine::warning("操作完成: 成功 1 / 失败 1"));

        assert!(buffer.search_matches("").is_empty());
        assert!(buffer.search_matches("   ").is_empty());

        let repo_a = buffer.search_matches("REPO-a");
        assert_eq!(repo_a.len(), 2);
        assert_eq!(repo_a[0].line_index, 1);
        assert_eq!(repo_a[1].line_index, 1);
        let line1 = buffer.lines()[1].formatted();
        assert_eq!(&line1[repo_a[0].byte_range.clone()], "repo-A");
        assert_eq!(&line1[repo_a[1].byte_range.clone()], "REPO-a");

        let failed = buffer.search_matches("失败");
        assert_eq!(failed.len(), 2);
        assert_eq!(failed[0].line_index, 2);
        assert_eq!(failed[1].line_index, 4);
    }

    #[test]
    fn display_columns_counts_ascii_and_cjk_widths() {
        assert_eq!(display_columns("abc"), 3);
        assert_eq!(display_columns("中文"), 4);
        assert_eq!(display_columns("a中b文"), 6);
    }
}
