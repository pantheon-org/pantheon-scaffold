#!/usr/bin/env bats

setup() {
  load test_helper
  common_setup
  new_repo
  write_file pkl/Moves.pkl
  write_file docs/adopting.md
  commit_all base
  BASE="$(git rev-parse HEAD)"
}

declare_move() {
  echo '  new { builtin = "x"; from = "a"; to = "b" }' >> pkl/Moves.pkl
}

@test "check-layout-move: passes when no move is added" {
  echo '/// from = a doc comment' >> pkl/Moves.pkl
  commit_all comment
  PR_TITLE='docs: x' run bash "$SCRIPTS/check-layout-move.sh" "$BASE"
  [ "$status" -eq 0 ]
  assert_output_has "No new moved file"
}

@test "check-layout-move: fails a new move without '!' and without the Upgrading entry" {
  declare_move
  commit_all move
  PR_TITLE='feat(layout): move x' run bash "$SCRIPTS/check-layout-move.sh" "$BASE"
  [ "$status" -eq 1 ]
  assert_output_has "title carries '!'"
  assert_output_has "docs/adopting.md says what moves"
}

@test "check-layout-move: passes a new move that is declared breaking" {
  declare_move
  echo "x moves" >> docs/adopting.md
  commit_all move
  PR_TITLE='feat(layout)!: move x' run bash "$SCRIPTS/check-layout-move.sh" "$BASE"
  [ "$status" -eq 0 ]
}

@test "check-layout-move: has nothing to judge without a base commit" {
  run bash "$SCRIPTS/check-layout-move.sh" ""
  [ "$status" -eq 0 ]
}
