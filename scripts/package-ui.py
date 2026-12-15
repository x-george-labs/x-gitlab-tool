#!/usr/bin/env python3
"""Package x-gitlab-tool-ui as no-install artifacts while respecting Cargo target env vars.

Default packaging strategy (no installer required):
- Windows: portable `.zip` archive (`x-gitlab-tool-ui_<version>_<arch>-portable.zip`)
- Linux  : portable `.tar.gz` archive (`x-gitlab-tool-ui_<version>_<arch>-portable.tar.gz`)
           (pass `--formats appimage` or `--formats portable,appimage` for AppImage via cargo-packager)
- macOS  : drag-and-drop `.dmg` image via `cargo-packager` (`--formats dmg`)

Why this script exists:
- Cargo target paths may be customized via CARGO_TARGET_DIR, CARGO_BUILD_TARGET_DIR,
  CARGO_BUILD_TARGET, or `.cargo/config.toml` (`build.target-dir` / `build.target`).
- Hardcoding `../../target/release` inside `crates/x-gitlab-tool-ui/Cargo.toml` breaks
  whenever those environment variables or Cargo config overrides are set.
- `cargo-packager` does not have a built-in portable `.zip` / `.tar.gz` format on Windows/Linux,
  so this script reuses the exact binaries & resources declared in `[package.metadata.packager]`
  for portable archives and delegates `dmg` / `app` / `appimage` / etc. to `cargo-packager`.

Usage:
    python scripts/package-ui.py
    python scripts/package-ui.py --formats portable
    python scripts/package-ui.py --formats appimage
    python scripts/package-ui.py --formats dmg
    python scripts/package-ui.py --profile dist --out-dir dist
    CARGO_TARGET_DIR=/tmp/rust-target python3 scripts/package-ui.py
    python scripts/package-ui.py --dry-run
"""

from __future__ import annotations

import argparse
import copy
import io
import json
import os
import platform
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path
from typing import Any

try:
    import tomllib
except ModuleNotFoundError:  # pragma: no cover - Python < 3.11 fallback
    try:
        import tomli as tomllib  # type: ignore[no-redef]
    except ModuleNotFoundError as exc:
        raise SystemExit(
            "Python 3.11+ (stdlib tomllib) or `tomli` is required to run scripts/package-ui.py."
        ) from exc


UI_PACKAGE = "x-gitlab-tool-ui"
UI_CRATE_REL = Path("crates") / "x-gitlab-tool-ui"
PORTABLE_FORMAT = "portable"


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def resolve_target_dir(
    root: Path,
    env: dict[str, str],
    cli_target_dir: str | None,
    *,
    allow_fallback: bool,
) -> Path:
    """Resolve Cargo's target directory via `cargo metadata`."""
    if cli_target_dir:
        resolved = Path(cli_target_dir)
        if not resolved.is_absolute():
            resolved = (Path.cwd() / resolved).resolve()
        env["CARGO_TARGET_DIR"] = str(resolved)
        return resolved

    cmd = ["cargo", "metadata", "--no-deps", "--format-version", "1"]
    proc = subprocess.run(
        cmd,
        cwd=root,
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    if proc.returncode == 0:
        metadata = json.loads(proc.stdout)
        return Path(metadata["target_directory"]).resolve()

    if not allow_fallback:
        stderr = proc.stderr.strip() or proc.stdout.strip()
        raise SystemExit(f"Failed to run `cargo metadata`: {stderr}")

    # Fallback for --dry-run in restricted environments where cargo cannot run.
    env_target = env.get("CARGO_TARGET_DIR") or env.get("CARGO_BUILD_TARGET_DIR")
    if env_target:
        p = Path(env_target)
        return p.resolve() if p.is_absolute() else (root / p).resolve()
    return (root / "target").resolve()


def _read_cargo_config_target(root: Path, env: dict[str, str]) -> str | None:
    """Read `[build].target` from workspace or $CARGO_HOME Cargo config if present."""
    candidates: list[Path] = [
        root / ".cargo" / "config.toml",
        root / ".cargo" / "config",
    ]
    cargo_home = env.get("CARGO_HOME")
    if cargo_home:
        candidates.append(Path(cargo_home) / "config.toml")
        candidates.append(Path(cargo_home) / "config")
    else:
        candidates.append(Path.home() / ".cargo" / "config.toml")
        candidates.append(Path.home() / ".cargo" / "config")

    for path in candidates:
        try:
            if not path.is_file():
                continue
            with path.open("rb") as f:
                cfg = tomllib.load(f)
        except OSError:
            continue
        target = cfg.get("build", {}).get("target")
        if isinstance(target, str) and target.strip():
            return target.strip()
        if isinstance(target, list) and len(target) == 1 and isinstance(target[0], str):
            val = target[0].strip()
            if val:
                return val
    return None


def resolve_target_triple(
    root: Path,
    env: dict[str, str],
    cli_target: str | None,
) -> str | None:
    if cli_target and cli_target.strip():
        return cli_target.strip()
    env_target = env.get("CARGO_BUILD_TARGET", "").strip()
    if env_target:
        return env_target
    return _read_cargo_config_target(root, env)


def detect_target_os(target_triple: str | None) -> str:
    if target_triple:
        lower = target_triple.lower()
        if "windows" in lower:
            return "windows"
        if "darwin" in lower or "apple" in lower:
            return "macos"
        if "linux" in lower:
            return "linux"
    if sys.platform in ("win32", "cygwin"):
        return "windows"
    if sys.platform == "darwin":
        return "macos"
    return "linux"


def detect_target_arch(target_triple: str | None) -> str:
    raw = target_triple.split("-", 1)[0].lower() if target_triple else platform.machine().lower()
    mapping = {
        "x86_64": "x64",
        "amd64": "x64",
        "aarch64": "arm64",
        "arm64": "arm64",
        "i686": "x86",
        "i386": "x86",
        "x86": "x86",
    }
    return mapping.get(raw, raw or "unknown")


def default_formats_for_os(target_os: str) -> list[str]:
    if target_os == "macos":
        return ["dmg"]
    return [PORTABLE_FORMAT]


def profile_subdir(profile: str) -> str:
    if profile == "dev":
        return "debug"
    return profile


def resolve_path_from_crate(crate_dir: Path, raw: str) -> str:
    path = Path(raw)
    if path.is_absolute():
        return str(path)
    return str((crate_dir / path).resolve())


def normalize_formats(raw_formats: list[str] | None) -> list[str] | None:
    if not raw_formats:
        return None
    result: list[str] = []
    for item in raw_formats:
        for part in item.split(","):
            fmt = part.strip().lower()
            if fmt and fmt not in result:
                result.append(fmt)
    return result or None


def build_packager_config(
    crate_dir: Path,
    binaries_dir: Path,
    out_dir: Path,
    target_triple: str | None,
    packager_formats: list[str] | None,
) -> dict[str, Any]:
    cargo_toml_path = crate_dir / "Cargo.toml"
    with cargo_toml_path.open("rb") as f:
        manifest = tomllib.load(f)

    package = manifest.get("package", {})
    packager = copy.deepcopy(package.get("metadata", {}).get("packager", {}))
    if not packager:
        raise SystemExit(
            f"Missing [package.metadata.packager] in {cargo_toml_path}"
        )

    # Inherit standard Cargo package fields if not explicitly overridden.
    packager.setdefault("name", package["name"])
    packager.setdefault("version", package["version"])
    if "authors" in package:
        packager.setdefault("authors", package["authors"])
    if "description" in package:
        packager.setdefault("description", package["description"])

    # Resolve relative paths against crates/x-gitlab-tool-ui/ so the generated
    # temporary config works regardless of where cargo-packager reads it from.
    if isinstance(packager.get("license-file"), str):
        packager["license-file"] = resolve_path_from_crate(
            crate_dir, packager["license-file"]
        )

    if isinstance(packager.get("icons"), list):
        packager["icons"] = [
            resolve_path_from_crate(crate_dir, item) if isinstance(item, str) else item
            for item in packager["icons"]
        ]

    if isinstance(packager.get("resources"), list):
        resolved_resources = []
        for item in packager["resources"]:
            if isinstance(item, str):
                resolved_resources.append(resolve_path_from_crate(crate_dir, item))
            elif isinstance(item, dict):
                updated = dict(item)
                if isinstance(updated.get("src"), str):
                    updated["src"] = resolve_path_from_crate(crate_dir, updated["src"])
                resolved_resources.append(updated)
            else:
                resolved_resources.append(item)
        packager["resources"] = resolved_resources

    if isinstance(packager.get("external-binaries"), list):
        packager["external-binaries"] = [
            resolve_path_from_crate(crate_dir, item) if isinstance(item, str) else item
            for item in packager["external-binaries"]
        ]

    # Always inject the resolved target/output directories.
    packager["binaries-dir"] = str(binaries_dir)
    packager["out-dir"] = str(out_dir)

    if target_triple:
        packager["target-triple"] = target_triple

    if packager_formats:
        packager["formats"] = packager_formats
    else:
        packager.pop("formats", None)

    # This script runs `cargo build` directly with matching --profile / --target / env.
    packager.pop("before-packaging-command", None)
    packager.pop("before_packaging_command", None)

    return packager


def _format_toml_key(key: str) -> str:
    if key and all(ch.isalnum() or ch in "-_" for ch in key):
        return key
    return json.dumps(key, ensure_ascii=False)


def _format_toml_value(value: Any) -> str:
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, float):
        return repr(value)
    if isinstance(value, str):
        return json.dumps(value, ensure_ascii=False)
    if isinstance(value, list):
        inner = ", ".join(_format_toml_value(v) for v in value)
        return f"[{inner}]"
    if isinstance(value, dict):
        items = ", ".join(
            f"{_format_toml_key(k)} = {_format_toml_value(v)}"
            for k, v in value.items()
        )
        return f"{{ {items} }}"
    raise TypeError(f"Unsupported TOML value type: {type(value)!r}")


def dump_toml(data: dict[str, Any], prefix: tuple[str, ...] = ()) -> str:
    """Serialize a Packager config dict to valid TOML."""
    lines: list[str] = []
    nested_tables: list[tuple[str, dict[str, Any]]] = []
    array_tables: list[tuple[str, list[dict[str, Any]]]] = []

    for key, value in data.items():
        if value is None:
            continue
        if isinstance(value, dict):
            nested_tables.append((key, value))
        elif isinstance(value, list) and value and all(isinstance(v, dict) for v in value):
            array_tables.append((key, value))
        else:
            lines.append(f"{_format_toml_key(key)} = {_format_toml_value(value)}")

    for key, items in array_tables:
        table_path = ".".join(_format_toml_key(p) for p in (*prefix, key))
        for item in items:
            if lines:
                lines.append("")
            lines.append(f"[[{table_path}]]")
            body = dump_toml(item, (*prefix, key)).rstrip()
            if body:
                lines.append(body)

    for key, subtable in nested_tables:
        table_path = ".".join(_format_toml_key(p) for p in (*prefix, key))
        if lines:
            lines.append("")
        lines.append(f"[{table_path}]")
        body = dump_toml(subtable, (*prefix, key)).rstrip()
        if body:
            lines.append(body)

    rendered = "\n".join(lines) + "\n"
    if not prefix:
        # Sanity-check our serializer by parsing back with tomllib.
        tomllib.loads(rendered)
    return rendered


def configured_binaries(config: dict[str, Any]) -> list[str]:
    binaries = config.get("binaries")
    names: list[str] = []
    if isinstance(binaries, list):
        for entry in binaries:
            if isinstance(entry, dict) and isinstance(entry.get("path"), str):
                names.append(entry["path"])
    return names or [UI_PACKAGE]


def expected_binary_path(
    binaries_dir: Path,
    bin_name: str,
    target_os: str,
) -> Path:
    if target_os == "windows" and not bin_name.lower().endswith(".exe"):
        filename = f"{bin_name}.exe"
    else:
        filename = bin_name
    return binaries_dir / filename


def portable_archive_path(
    config: dict[str, Any],
    out_dir: Path,
    target_os: str,
    target_arch: str,
) -> Path:
    pkg_name = config.get("name", UI_PACKAGE)
    version = config.get("version", "0.0.0")
    ext = "zip" if target_os == "windows" else "tar.gz"
    return out_dir / f"{pkg_name}_{version}_{target_arch}-portable.{ext}"


def collect_portable_entries(
    config: dict[str, Any],
    binaries_dir: Path,
    target_os: str,
) -> list[tuple[Path, str, bool]]:
    """Return `(src_path, archive_rel_path, is_executable)` tuples for a portable bundle."""
    entries: list[tuple[Path, str, bool]] = []

    for bin_name in configured_binaries(config):
        bin_path = expected_binary_path(binaries_dir, bin_name, target_os)
        entries.append((bin_path, bin_path.name, True))

    resources = config.get("resources")
    if isinstance(resources, list):
        for item in resources:
            if isinstance(item, str):
                src = Path(item)
                target_rel = src.name
            elif isinstance(item, dict) and isinstance(item.get("src"), str):
                src = Path(item["src"])
                target_rel = str(item.get("target") or src.name)
            else:
                continue

            if src.is_dir():
                for child in sorted(src.rglob("*")):
                    if child.is_file():
                        rel = (Path(target_rel) / child.relative_to(src)).as_posix()
                        entries.append((child, rel, False))
            else:
                rel = Path(target_rel).as_posix().lstrip("/")
                entries.append((src, rel, False))

    return entries


def _find_linux_icon(config: dict[str, Any]) -> Path | None:
    icons = config.get("icons")
    if not isinstance(icons, list):
        return None
    pngs = [Path(p) for p in icons if isinstance(p, str) and p.lower().endswith(".png")]
    for preferred in ("256x256.png", "512x512.png", "icon.png", "128x128.png"):
        for p in pngs:
            if p.name.lower() == preferred and p.is_file():
                return p
    for p in pngs:
        if p.is_file():
            return p
    return None


def _render_linux_desktop_entry(config: dict[str, Any], main_bin: str) -> bytes:
    product_name = config.get("product-name") or config.get("name") or UI_PACKAGE
    comment = config.get("description") or "Desktop UI for x-gitlab-tool"
    identifier = config.get("identifier") or main_bin
    content = (
        "[Desktop Entry]\n"
        "Type=Application\n"
        f"Name={product_name}\n"
        f"Comment={comment}\n"
        f"Exec={main_bin}\n"
        f"Icon={identifier}\n"
        "Terminal=false\n"
        "Categories=Development;\n"
        f"StartupWMClass={identifier}\n"
    )
    return content.encode("utf-8")


def create_portable_archive(
    config: dict[str, Any],
    binaries_dir: Path,
    out_dir: Path,
    target_os: str,
    target_arch: str,
) -> Path:
    archive_path = portable_archive_path(config, out_dir, target_os, target_arch)
    root_folder = f"{config.get('name', UI_PACKAGE)}_{config.get('version', '0.0.0')}_{target_arch}"
    entries = collect_portable_entries(config, binaries_dir, target_os)

    for src, _, _ in entries:
        if not src.is_file():
            raise SystemExit(f"[package-ui] Missing file for portable archive: {src}")

    out_dir.mkdir(parents=True, exist_ok=True)
    if archive_path.exists():
        archive_path.unlink()

    if target_os == "windows":
        with zipfile.ZipFile(archive_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
            for src, rel, is_exec in entries:
                arcname = f"{root_folder}/{rel}"
                info = zipfile.ZipInfo.from_file(src, arcname=arcname)
                info.compress_type = zipfile.ZIP_DEFLATED
                mode = 0o100755 if is_exec else 0o100644
                info.external_attr = mode << 16
                zf.writestr(info, src.read_bytes())
    else:
        with tarfile.open(archive_path, "w:gz") as tf:
            for src, rel, is_exec in entries:
                arcname = f"{root_folder}/{rel}"
                info = tf.gettarinfo(str(src), arcname=arcname)
                info.mode = 0o755 if is_exec else 0o644
                info.uid = 0
                info.gid = 0
                info.uname = ""
                info.gname = ""
                with src.open("rb") as f:
                    tf.addfile(info, f)

            if target_os == "linux":
                identifier = config.get("identifier") or UI_PACKAGE
                icon_src = _find_linux_icon(config)
                if icon_src is not None:
                    icon_arcname = f"{root_folder}/{identifier}.png"
                    info = tf.gettarinfo(str(icon_src), arcname=icon_arcname)
                    info.mode = 0o644
                    info.uid = 0
                    info.gid = 0
                    info.uname = ""
                    info.gname = ""
                    with icon_src.open("rb") as f:
                        tf.addfile(info, f)

                desktop_bytes = _render_linux_desktop_entry(config, configured_binaries(config)[0])
                desktop_info = tarfile.TarInfo(name=f"{root_folder}/{identifier}.desktop")
                desktop_info.size = len(desktop_bytes)
                desktop_info.mode = 0o644
                tf.addfile(desktop_info, io.BytesIO(desktop_bytes))

    return archive_path


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=(
            "Build and package x-gitlab-tool-ui (default: portable .zip on Windows, "
            "portable .tar.gz on Linux, .dmg on macOS)."
        )
    )
    parser.add_argument(
        "--profile",
        default="release",
        help="Cargo build profile (default: release; e.g. dev, release, dist).",
    )
    parser.add_argument(
        "--debug",
        action="store_true",
        help="Shortcut for --profile dev.",
    )
    parser.add_argument(
        "--target",
        default=None,
        help="Rust target triple (defaults to $CARGO_BUILD_TARGET / Cargo config if set, else native host).",
    )
    parser.add_argument(
        "--target-dir",
        default=None,
        help="Override Cargo target directory (otherwise uses cargo metadata / $CARGO_TARGET_DIR).",
    )
    parser.add_argument(
        "--out-dir",
        default=None,
        help="Output directory for generated packages (defaults to $PACKAGER_OUT_DIR or <target-dir>/[<target>/]packager).",
    )
    parser.add_argument(
        "--formats",
        nargs="+",
        default=None,
        help=(
            "Formats to build (default: portable on Windows/Linux, dmg on macOS). "
            "Supports `portable` plus cargo-packager formats (dmg, app, appimage, deb, pacman, nsis, wix)."
        ),
    )
    parser.add_argument(
        "--skip-build",
        action="store_true",
        help="Skip `cargo build` and package an existing binary.",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Print resolved paths, formats, commands, and generated Packager.toml without executing.",
    )
    parser.add_argument(
        "-v",
        "--verbose",
        action="store_true",
        help="Pass --verbose to cargo packager.",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(sys.argv[1:] if argv is None else argv)
    profile = "dev" if args.debug else args.profile

    root = repo_root()
    crate_dir = root / UI_CRATE_REL
    env = os.environ.copy()

    target_dir = resolve_target_dir(
        root,
        env,
        args.target_dir,
        allow_fallback=args.dry_run,
    )
    target_triple = resolve_target_triple(root, env, args.target)
    target_os = detect_target_os(target_triple)
    target_arch = detect_target_arch(target_triple)
    prof_dir = profile_subdir(profile)

    formats = normalize_formats(args.formats) or default_formats_for_os(target_os)
    want_portable = PORTABLE_FORMAT in formats
    packager_formats = [f for f in formats if f != PORTABLE_FORMAT]

    if target_triple:
        binaries_dir = target_dir / target_triple / prof_dir
        default_out_dir = target_dir / target_triple / "packager"
    else:
        binaries_dir = target_dir / prof_dir
        default_out_dir = target_dir / "packager"

    raw_out_dir = args.out_dir or env.get("PACKAGER_OUT_DIR", "").strip()
    if raw_out_dir:
        out_path = Path(raw_out_dir)
        out_dir = out_path.resolve() if out_path.is_absolute() else (Path.cwd() / out_path).resolve()
    else:
        out_dir = default_out_dir.resolve()

    config = build_packager_config(
        crate_dir,
        binaries_dir,
        out_dir,
        target_triple,
        packager_formats or None,
    )
    config_toml = dump_toml(config) if packager_formats else ""

    build_cmd = ["cargo", "build", "-p", UI_PACKAGE]
    if profile == "release":
        build_cmd.append("--release")
    elif profile != "dev":
        build_cmd.extend(["--profile", profile])
    if target_triple:
        build_cmd.extend(["--target", target_triple])

    packager_cmd_base = ["cargo", "packager"]
    if profile == "release":
        packager_cmd_base.append("--release")
    elif profile != "dev":
        packager_cmd_base.extend(["--profile", profile])
    if args.verbose:
        packager_cmd_base.append("--verbose")

    if args.dry_run:
        print(f"repo_root    : {root}")
        print(f"target_dir   : {target_dir}")
        print(f"target_triple: {target_triple or '<host default>'}")
        print(f"target_os    : {target_os} ({target_arch})")
        print(f"profile      : {profile} ({prof_dir})")
        print(f"formats      : {', '.join(formats)}")
        print(f"binaries_dir : {binaries_dir}")
        print(f"out_dir      : {out_dir}")
        if not args.skip_build:
            print(f"build_cmd    : {' '.join(build_cmd)}")
        if want_portable:
            print(
                f"portable_out : {portable_archive_path(config, out_dir, target_os, target_arch)}"
            )
        if packager_formats:
            print(f"packager_cmd : {' '.join(packager_cmd_base)} --config <temp Packager.toml>")
            print("\n--- Generated Packager.toml ---")
            print(config_toml, end="")
        return 0

    if not args.skip_build:
        print(f"[package-ui] Building: {' '.join(build_cmd)}")
        subprocess.run(build_cmd, cwd=root, env=env, check=True)

    for bin_name in configured_binaries(config):
        bin_path = expected_binary_path(binaries_dir, bin_name, target_os)
        if not bin_path.is_file():
            raise SystemExit(
                f"[package-ui] Expected compiled binary not found: {bin_path}\n"
                f"Check CARGO_TARGET_DIR / CARGO_BUILD_TARGET / --profile settings."
            )

    out_dir.mkdir(parents=True, exist_ok=True)
    produced: list[Path] = []

    if want_portable:
        archive = create_portable_archive(config, binaries_dir, out_dir, target_os, target_arch)
        produced.append(archive)
        print(f"[package-ui] Portable archive created: {archive}")

    if packager_formats:
        with tempfile.TemporaryDirectory(prefix="x-gitlab-tool-packager-") as tmp_dir:
            tmp_config = Path(tmp_dir) / "Packager.toml"
            tmp_config.write_text(config_toml, encoding="utf-8")

            packager_cmd = [*packager_cmd_base, "--config", str(tmp_config)]
            print(f"[package-ui] Packaging: {' '.join(packager_cmd)}")
            proc = subprocess.run(packager_cmd, cwd=crate_dir, env=env, check=False)
            if proc.returncode != 0:
                print(
                    "[package-ui] cargo-packager failed. If not installed yet, run:\n"
                    "  cargo install cargo-packager --locked",
                    file=sys.stderr,
                )
                return proc.returncode

    print(f"[package-ui] Output directory: {out_dir}")
    for item in produced:
        print(f"  - {item}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
