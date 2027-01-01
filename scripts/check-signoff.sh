#!/bin/sh
# Checks for a Developer Certificate of Origin sign-off (https://developercertificate.org/).
#
#   check-signoff.sh --msg-file <file>   check one commit message (git commit-msg hook)
#   check-signoff.sh --range <a>..<b>    check every non-merge commit in a range (CI)
#
# Commits authored by bots (author name ending in "[bot]") are exempt.
set -eu

has_signoff() {
  grep -Eq '^Signed-off-by: .+ <.+>$'
}

case "${1:-}" in
  --msg-file)
    if ! has_signoff < "$2"; then
      echo "error: commit is missing a DCO sign-off. Commit with 'git commit -s'." >&2
      echo "       See CONTRIBUTING.md#commits." >&2
      exit 1
    fi
    ;;
  --range)
    failed=0
    for sha in $(git rev-list --no-merges "$2"); do
      author=$(git log -1 --format='%an' "$sha")
      case "$author" in *"[bot]") continue ;; esac
      if ! git log -1 --format='%B' "$sha" | has_signoff; then
        echo "error: $(git log -1 --format='%h %s' "$sha") is missing a DCO sign-off." >&2
        failed=1
      fi
    done
    if [ "$failed" -ne 0 ]; then
      echo "Fix with: git rebase --signoff <base> && git push --force-with-lease" >&2
      exit 1
    fi
    ;;
  *)
    echo "usage: $0 --msg-file <file> | --range <a>..<b>" >&2
    exit 2
    ;;
esac
