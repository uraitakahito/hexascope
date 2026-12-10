#!/usr/bin/env bash
# 字の見張り（ci/check-wording.sh）が、悪い例を「当たった」訳で落とすかを見る（当てなければ落とす）。
# 終了コードだけでなく、当たった file と行と NG の行が stderr に出ることまで見る（script が壊れて落ちただけ、を通さない）。
# 空白を含む folder に置いた file も当てること（file の名を 1 つずつ渡せているか）も見る。
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)

fail() {
  echo "NG: $*" >&2
  exit 1
}

# 悪い例 1 つ: exit 1 で、stderr に「<file>:<行>:」と「NG: 公開する字に」が出る。
expect_hit() {
  local file=$1 err status=0
  err=$("$here/check-wording.sh" "$file" 2>&1 >/dev/null) || status=$?
  [ "$status" -eq 1 ] || fail "$file: exit 1 でない（${status}）"
  printf '%s\n' "$err" | grep -qF "$file:3:" || fail "$file: 当たった file と行が出ない: $err"
  printf '%s\n' "$err" | grep -q '^NG: 公開する字に' || fail "$file: NG の行が出ない: $err"
}

# bad-locale.ftl は、画面の訳の file（crates/app/locales）の英語の字の例。
for name in bad-wording.md bad-home.md bad-label.md bad-usage.md bad-locale.ftl bad-source.md bad-source-locale.ftl bad-actor.md \
  bad-destination-task.md bad-destination-actor.md bad-destination-graph.md bad-destination-label.ftl \
  bad-session.md bad-session-locale.ftl bad-member.md; do
  expect_hit "$here/testdata/$name"
done

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/with space"
cp "$here/testdata/bad-wording.md" "$tmp/with space/bad.md"
expect_hit "$tmp/with space/bad.md"

# 当たらない file は exit 0。
printf '# 見張りの試し\n\nmacOS でも動く。ラベルで絞り込む。データソースを選ぶ。\n' > "$tmp/good.md"
"$here/check-wording.sh" "$tmp/good.md" >/dev/null 2>&1 || fail "当たらない file で落ちた"

# 前の名を述べる鉤括弧の「アクター」「担当」は当てない。
printf '# 見張りの試し\n\n項目「アクター」を「セッション」に、「担当」を「メンバー」に替えた。\n' > "$tmp/quoted.md"
"$here/check-wording.sh" "$tmp/quoted.md" >/dev/null 2>&1 || fail "鉤括弧の「アクター」「担当」で落ちた"

# CHANGELOG.md の「源」「席」は当てない（出した版の記録）。ほかの前の呼び方は当てる。
mkdir "$tmp/log"
printf '# 変えたこと\n\n外の源を足した版。\n' > "$tmp/log/CHANGELOG.md"
"$here/check-wording.sh" "$tmp/log/CHANGELOG.md" >/dev/null 2>&1 || fail "CHANGELOG.md の「源」で落ちた"
printf '# 変えたこと\n\n点の種類「席ごとの使用量と出来事」を足した版。\n' > "$tmp/log/CHANGELOG.md"
"$here/check-wording.sh" "$tmp/log/CHANGELOG.md" >/dev/null 2>&1 || fail "CHANGELOG.md の「席」で落ちた"
printf '# 変えたこと\n\n費えの画面を足した版。\n' > "$tmp/log/CHANGELOG.md"
expect_hit "$tmp/log/CHANGELOG.md"

# CHANGELOG.md の「アクター」「担当」も当てない（出した版の記録）。
printf '# 変えたこと\n\n点の種類をアクターごとにした版。DevOps Engineer 担当が起こす。\n' > "$tmp/log/CHANGELOG.md"
"$here/check-wording.sh" "$tmp/log/CHANGELOG.md" >/dev/null 2>&1 || fail "CHANGELOG.md の「アクター」「担当」で落ちた"

# CHANGELOG.md の行き先の path は当てない（0.16.0 の節に、前に外した link の path が残る。出した版の記録）。
printf '# 変えたこと\n\n課題の筋への link（<callboardLink>/messages/tasks/<Key>）を足した版。\n' > "$tmp/log/CHANGELOG.md"
"$here/check-wording.sh" "$tmp/log/CHANGELOG.md" >/dev/null 2>&1 || fail "CHANGELOG.md の行き先の path で落ちた"

# 見る file が無ければ exit 1。
status=0
"$here/check-wording.sh" "$tmp/nothing-here" >/dev/null 2>&1 || status=$?
[ "$status" -eq 1 ] || fail "見る file が無いのに exit 1 でない（${status}）"

echo "ok: 字の見張りは、悪い例 15 個と空白のある path を当て、当たらない file・鉤括弧の「アクター」「担当」と CHANGELOG.md の「源」「席」「アクター」「担当」・行き先の path を通す"
