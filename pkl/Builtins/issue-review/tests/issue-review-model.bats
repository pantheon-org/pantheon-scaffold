#!/usr/bin/env bats
# shellcheck disable=SC2016

# issue-review-model.sh runs the model of the issue review, then the fallback, and outputs the verdict. When every model refuses with a
# usage limit it ends green with a notice and no verdict (#874); any other failure stays red. `opencode` is a stand-in: it logs the
# model it was called with, refuses with a usage limit for a model in $LIMITED and fails for one in $BROKEN.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export RUNNER_TEMP="$WORK" GITHUB_OUTPUT="$WORK/output" GITHUB_STEP_SUMMARY="$WORK/summary"
  export CONFIG='{"plugin":[]}' MODEL=go/primary FALLBACK_MODEL=zen/free LIMITED="" BROKEN=""
  stub opencode '
    model="$3"
    echo "$model" >> "$WORK/calls"
    echo "from $model"
    case " $LIMITED " in *" $model "*)
      printf "\033[91m\033[1mError: \033[0mMonthly usage limit reached for 100%% of %s.\n" "$model" >&2
      exit 1 ;;
    esac
    case " $BROKEN " in *" $model "*)
      echo "Error: the model is not found" >&2
      exit 1 ;;
    esac'
  : > "$WORK/output"
}

run_model() {
  run bash "$REPO_ROOT/pkl/Builtins/issue-review/assets/issue-review-model.sh"
}

verdict() {
  sed -n 's/^verdict=//p' "$WORK/output" | base64 -d
}

@test "a model that answers is the only one called and its answer is the verdict" {
  run_model
  [ "$status" -eq 0 ]
  [ "$(cat "$WORK/calls")" = go/primary ]
  [ "$(verdict)" = "from go/primary" ]
  [ -s "$WORK/review/opencode.json" ]
}

@test "the fallback answers when the primary is at its usage limit" {
  export LIMITED=go/primary
  run_model
  [ "$status" -eq 0 ]
  [ "$(verdict)" = "from zen/free" ]
  [[ "$output" == *"::warning::The run of go/primary failed; running the fallback zen/free."* ]]
}

@test "every model at its usage limit ends green with a notice that names the limit and no verdict" {
  export LIMITED="go/primary zen/free"
  run_model
  [ "$status" -eq 0 ]
  [ ! -s "$WORK/output" ]
  [[ "$output" == *"::notice::Issue review skipped"*"go/primary: Error: Monthly usage limit reached for 100%25 of go/primary."*"zen/free: Error: Monthly usage limit reached"* ]]
  grep -q "Issue review skipped" "$WORK/summary"
}

@test "one model at its usage limit without a fallback ends green with the notice" {
  export LIMITED=go/primary FALLBACK_MODEL=""
  run_model
  [ "$status" -eq 0 ]
  [ ! -s "$WORK/output" ]
  [[ "$output" == *"::notice::Issue review skipped"* ]]
}

@test "a fallback that fails for another reason keeps the run red" {
  export LIMITED=go/primary BROKEN=zen/free
  run_model
  [ "$status" -ne 0 ]
  [ ! -s "$WORK/output" ]
  [[ "$output" != *"::notice::"* ]]
  [[ "$output" == *"Error: the model is not found"* ]]
}

@test "a primary that fails for another reason keeps the run red when the fallback is at its limit" {
  export BROKEN=go/primary LIMITED=zen/free
  run_model
  [ "$status" -ne 0 ]
  [[ "$output" != *"::notice::"* ]]
}
