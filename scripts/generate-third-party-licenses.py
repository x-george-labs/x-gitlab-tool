#!/usr/bin/env python3
"""Generate THIRD_PARTY_LICENSES.md from Cargo.lock dependencies.

Why this script exists:
- Binary releases must ship the license texts of every bundled third-party crate.
- `cargo metadata` gives the local path of each dependency's extracted source,
  so we can copy the exact LICENSE/COPYING/NOTICE files that upstream shipped.
- Identical texts are deduplicated by content hash; the index still maps every
  crate to the exact text it uses.

Usage:
    python3 scripts/generate-third-party-licenses.py

Run `cargo fetch` first if any dependency source has not been downloaded yet.
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import subprocess
import sys
from collections import OrderedDict
from dataclasses import dataclass, field

OUTPUT = "THIRD_PARTY_LICENSES.md"
LICENSE_PREFIXES = ("LICENSE", "COPYING", "UNLICENSE", "NOTICE")


@dataclass
class LicenseText:
    """One unique license text shared by one or more crates."""

    ident: str
    text: str
    digest: str
    kind: str
    file_names: set[str] = field(default_factory=set)
    crates: list[str] = field(default_factory=list)


def run_metadata() -> dict:
    """Return `cargo metadata` output, failing loudly on errors."""
    try:
        raw = subprocess.check_output(
            ["cargo", "metadata", "--format-version", "1"], text=True
        )
    except (OSError, subprocess.CalledProcessError) as exc:
        sys.exit(f"cargo metadata failed: {exc}")
    return json.loads(raw)


def detect_kind(text: str) -> str:
    """Best-effort license name for the section heading.

    The full text below each heading is authoritative; this label only helps
    readers find a license quickly. Check the more specific families before
    MIT, because several Apache/Unicode texts also mention MIT.
    """
    lowered = text.lower()
    if "gnu affero general public license" in lowered:
        return "AGPL-3.0"
    if "apache license" in lowered and "version 2.0" in lowered:
        if "llvm exception" in lowered:
            return "Apache-2.0 WITH LLVM-exception"
        return "Apache-2.0"
    if "unicode license" in lowered or "unicode, inc." in lowered:
        return "Unicode-3.0"
    if "cdla-permissive" in lowered:
        return "CDLA-Permissive-2.0"
    if "cc0 1.0" in lowered or "creative commons legal code" in lowered:
        return "CC0-1.0"
    if "this is free and unencumbered software released into the public domain" in lowered:
        return "Unlicense"
    if "mit no attribution" in lowered:
        return "MIT-0"
    if "permission is hereby granted, free of charge" in lowered:
        return "MIT"
    if "redistribution and use in source and binary forms" in lowered:
        return "BSD-3-Clause" if "neither the name" in lowered else "BSD-2-Clause"
    if (
        "permission to use, copy, modify, and/or distribute" in lowered
        or "permission to use, copy, modify, and distribute" in lowered
    ):
        return "ISC"
    if "zlib license" in lowered or "this software is provided 'as-is'" in lowered:
        return "Zlib"
    return "其他/自定义"


def normalize(text: str) -> str:
    """Normalize line endings and trailing whitespace so duplicates dedupe well."""
    text = text.replace("\r\n", "\n").replace("\r", "\n")
    return text.rstrip() + "\n"


def collect(packages: list[dict]) -> tuple[OrderedDict[str, LicenseText], list[dict], dict[str, list[tuple[str, str]]]]:
    """Read license files for every crate and deduplicate their contents.

    Returns the unique texts, crates without any license file, and a mapping
    from crate label to the exact (file name, text id) pairs that crate shipped.
    The mapping matters because one deduplicated text may be named `LICENSE` in
    one crate and `LICENSE-MIT` in another; the index must show the real name.
    """
    texts: OrderedDict[str, LicenseText] = OrderedDict()
    missing: list[dict] = []
    assignments: dict[str, list[tuple[str, str]]] = {}

    for pkg in sorted(packages, key=lambda p: (p["name"], p["version"])):
        crate_label = f'{pkg["name"]} {pkg["version"]}'
        crate_dir = os.path.dirname(pkg["manifest_path"])
        try:
            entries = os.listdir(crate_dir)
        except OSError:
            missing.append({**pkg, "reason": "源码目录不存在，请先运行 cargo fetch"})
            continue

        license_files = sorted(
            name
            for name in entries
            if os.path.isfile(os.path.join(crate_dir, name))
            and name.upper().startswith(LICENSE_PREFIXES)
        )
        if not license_files:
            missing.append({**pkg, "reason": "该 crate 未随包附带 LICENSE/COPYING/NOTICE 文件"})
            continue

        for name in license_files:
            path = os.path.join(crate_dir, name)
            try:
                raw = open(path, "rb").read()
            except OSError as exc:
                missing.append({**pkg, "reason": f"读取 {name} 失败: {exc}"})
                continue

            text = normalize(raw.decode("utf-8", errors="replace"))
            digest = hashlib.sha256(text.encode("utf-8")).hexdigest()
            entry = texts.get(digest)
            if entry is None:
                entry = LicenseText(
                    ident=f"L{len(texts) + 1:03d}",
                    text=text,
                    digest=digest,
                    kind=detect_kind(text),
                )
                texts[digest] = entry
            entry.file_names.add(name)
            entry.crates.append(crate_label)
            assignments.setdefault(crate_label, []).append((name, entry.ident))

    return texts, missing, assignments


def escape_cell(value: str) -> str:
    """Escape Markdown table cells."""
    return value.replace("|", "\\|").replace("\n", " ")


def build_markdown(
    packages: list[dict],
    texts: OrderedDict[str, LicenseText],
    missing: list[dict],
    assignments: dict[str, list[tuple[str, str]]],
) -> str:
    """Render the complete notices document."""
    by_crate = {
        crate: [f"`{name}` → {ident}" for name, ident in files]
        for crate, files in assignments.items()
    }
    total_files = sum(len(refs) for refs in assignments.values())

    lines: list[str] = [
        "# 第三方组件完整许可文本",
        "",
        "本文件是 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) 的补充，收录",
        "`Cargo.lock` 中全部第三方 crate 随包附带的完整许可文本。",
        "",
        "- **生成方式**：读取 `cargo metadata` 指向的本地 registry 源码目录，提取每个 crate",
        "  根目录下的 `LICENSE*`、`COPYING*`、`UNLICENSE*`、`NOTICE*` 文件。",
        "- **去重方式**：按规范化后的文本内容哈希去重；同一文本只收录一次，索引中标注",
        "  各组件对应的文本编号。",
        "- **版权归属**：各文本中的版权声明归对应组件作者所有。",
        "- **重新生成**：依赖变更后运行 `python3 scripts/generate-third-party-licenses.py`。",
        "",
        "## 统计",
        "",
        f"- 第三方组件：{len(packages)} 个",
        f"- 许可文件：{total_files} 个",
        f"- 去重后唯一文本：{len(texts)} 份",
        f"- 未随包附带许可文件的组件：{len(missing)} 个",
        "",
        "## 组件与许可文本索引",
        "",
        "| 组件 | 版本 | Cargo 声明许可 | 许可文本 |",
        "| --- | --- | --- | --- |",
    ]

    for pkg in sorted(packages, key=lambda p: (p["name"], p["version"])):
        crate_label = f'{pkg["name"]} {pkg["version"]}'
        refs = by_crate.get(crate_label, [])
        ref_text = "; ".join(refs) if refs else "见下方缺失清单"
        lines.append(
            "| `{}` | {} | {} | {} |".format(
                escape_cell(pkg["name"]),
                escape_cell(pkg["version"]),
                escape_cell(pkg.get("license") or "未声明"),
                escape_cell(ref_text),
            )
        )

    if missing:
        lines += [
            "",
            "## 未随包附带许可文件的组件",
            "",
            "以下 crate 在发布的源码包中没有 `LICENSE*` / `COPYING*` / `NOTICE*` 文件。",
            "其许可以下方 `Cargo.toml` 声明及上游仓库为准。",
            "",
            "| 组件 | 版本 | Cargo 声明许可 | 仓库 | 说明 |",
            "| --- | --- | --- | --- | --- |",
        ]
        for pkg in missing:
            repo = pkg.get("repository") or f'https://crates.io/crates/{pkg["name"]}'
            lines.append(
                "| `{}` | {} | {} | [{}]({}) | {} |".format(
                    escape_cell(pkg["name"]),
                    escape_cell(pkg["version"]),
                    escape_cell(pkg.get("license") or "未声明"),
                    escape_cell(repo.replace("https://", "").replace("http://", "")),
                    repo,
                    escape_cell(pkg["reason"]),
                )
            )

    lines += ["", "## 许可文本", ""]
    for entry in texts.values():
        lines += [
            f"### {entry.ident} · {entry.kind}",
            "",
            f"- 使用组件数：{len(set(entry.crates))}",
            f"- 来源文件名：{', '.join(f'`{name}`' for name in sorted(entry.file_names))}",
            f"- SHA-256：`{entry.digest}`",
            "",
            "````text",
            entry.text.rstrip(),
            "````",
            "",
        ]

    return "\n".join(lines).rstrip() + "\n"


def main() -> None:
    metadata = run_metadata()
    # Only registry/git dependencies are third-party; path packages are ours.
    packages = [p for p in metadata["packages"] if p.get("source") is not None]
    texts, missing, assignments = collect(packages)
    markdown = build_markdown(packages, texts, missing, assignments)
    with open(OUTPUT, "w", encoding="utf-8") as handle:
        handle.write(markdown)
    print(
        f"wrote {OUTPUT}: {len(packages)} crates, {len(texts)} unique texts, "
        f"{len(missing)} missing license files"
    )


if __name__ == "__main__":
    main()
