#!/usr/bin/env bats

# macOS's sed reads the word after a bare `-i` as the backup suffix, and CI's GNU sed does not, so a script that uses
# it passes every other test there and fails on a Mac. `sed -i.bak` works in both.

setup() {
  load test_helper
  common_setup
  cd "$REPO_ROOT" || return
  bare_in_place='(^|[^[:alnum:]_.-])sed( +-[[:alnum:]]+)* +(-[[:alnum:]]*i|--in-place)( |$)'
}

@test "sed-in-place: the pattern finds sed -i without a suffix, and accepts one with a suffix" {
  for line in 'sed -i s/a/b/ f' '  sed -i -e s/a/b/ f' "sed -E -i 's/a/b/' f" 'x && sed -Ei s/a/b/ f' "sed -i '' s/a/b/ f" 'sed --in-place s/a/b/ f'; do
    run grep -E "$bare_in_place" <<< "$line"
    [ "$status" -eq 0 ] || { echo "not found: $line"; return 1; }
  done
  for line in 'sed -i.bak s/a/b/ f' 'sed -E -i.bak s/a/b/ f' 'sed s/-i/b/ f' 'sed -E s/a/b/ f | grep -i b'; do
    run grep -E "$bare_in_place" <<< "$line"
    [ "$status" -eq 1 ] || { echo "found: $line"; return 1; }
  done
}

@test "sed-in-place: no script this repository runs or ships uses sed -i without a suffix" {
  # 0 is a match, 1 is none, and anything else is a search that did not run.
  run git grep -nE "$bare_in_place" -- .github/scripts 'pkl/Builtins/*/assets/*'
  echo "$output"
  [ "$status" -eq 1 ]
}
