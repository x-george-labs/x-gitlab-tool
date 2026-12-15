#!/usr/bin/env bash
# 将当前 HEAD 的代码以“仅保留脱敏 docs/assets/ 的单次快照”推送到 github 远端，
# 剔除 docs/ai/ 等内部文档，并确保发布快照的 .gitignore 忽略 /docs/ai/。
# 用法: scripts/publish-github.sh [remote=github] [branch=main]
set -euo pipefail

remote="${1:-github}"
branch="${2:-main}"
root="$(git rev-parse --show-toplevel)"
tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

git archive HEAD | tar -x -C "$tmp"
find "$tmp/docs" -mindepth 1 -maxdepth 1 ! -name assets -exec rm -rf {} + 2>/dev/null || true
rm -rf "$tmp/docs/assets"
mkdir -p "$tmp/docs"
cp -R "$root/docs/assets" "$tmp/docs/assets"

if [ -f "$tmp/.gitignore" ] && ! grep -Eq '^[[:space:]]*/?docs/ai/?[[:space:]]*$' "$tmp/.gitignore"; then
  printf '\n# AI 中间产物文档（仅允许在 dev 分支提交，main 分支忽略）\n/docs/ai/\n' >> "$tmp/.gitignore"
fi

cd "$tmp"
git init -q
git add -A

name="${GIT_AUTHOR_NAME:-$(git -C "$root" config user.name 2>/dev/null || true)}"
email="${GIT_AUTHOR_EMAIL:-$(git -C "$root" config user.email 2>/dev/null || true)}"
name="${name:-x-gitlab-tool}"
email="${email:-noreply@example.com}"

git -c user.name="$name" -c user.email="$email" commit -qm "publish: $(git -C "$root" rev-parse --short HEAD)"

url="$(git -C "$root" remote get-url --push "$remote" 2>/dev/null || git -C "$root" remote get-url "$remote")"
git push --force "$url" "HEAD:$branch"
