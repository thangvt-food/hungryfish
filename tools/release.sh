#!/usr/bin/env bash
# Phát hành một bản mới: đổi version, commit, tag, đẩy lên GitHub Actions.
# Build + ký + tải bản cập nhật tự động chạy trên CI, máy.local chỉ cần chạy script này.
#
#   tools/release.sh 0.2.1 "sửa cá mập bơi ngược"
set -euo pipefail

V="${1:?usage: tools/release.sh X.Y.Z [ghi chu]}"; shift || true
NOTES="${1:-HungryFish $V}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
[[ $V =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "version phải là X.Y.Z" >&2; exit 1; }
git -C "$ROOT" rev-parse --is-inside-work-tree >/dev/null

cd "$ROOT"
if ! git diff --quiet --exit-code || [ -n "$(git status --porcelain)" ]; then
  echo "Working tree còn thay đổi. Commit hoặc stash trước." >&2
  git status --short
  exit 1
fi

python3 -I - "$V" <<'PY'
import re, sys
v = sys.argv[1]
p = "tauri.conf.json"
s = open(p, encoding="utf-8").read()
s = re.sub(r'("version"\s*:\s*")[^"]*(")', r"\g<1>" + v + r"\g<2>", s, count=1)
open(p, "w", encoding="utf-8").write(s)
p = "Cargo.toml"
s = open(p, encoding="utf-8").read()
s = re.sub(r'(?m)^version = "[^"]*"', 'version = "%s"' % v, s, count=1)
open(p, "w", encoding="utf-8").write(s)
PY

# đồng bộ Cargo.lock với version mới (cargo tự vá mục của gói cục bộ)
cargo check --quiet


git add tauri.conf.json Cargo.toml Cargo.lock
git commit -m "release: $V"
git tag "v$V"
git push origin HEAD
git push origin "v$V"

echo
echo "tag v$V đã đẩy lên -> theo dõi build:  gh run watch"
echo "xong thì mở game cũ bấm 'Kiểm tra bản mới'."
