#!/usr/bin/env bats
# shellcheck disable=SC2016 # text for a file, a stub or a query, not to be expanded here
# The scripts of the project-retrospective skill (.agents/skills/project-retrospective/scripts), against its template and schema.

load test_helper

setup() {
  common_setup
  SKILL="$REPO_ROOT/.agents/skills/project-retrospective"
  cp "$SKILL/assets/templates/retrospective.yaml" report.yaml
}

# review: a release review in review.yaml, beside the report it follows.
review() {
  cp "$SKILL/assets/templates/release-review.yaml" review.yaml
  cp report.yaml retrospective.yaml
}

# edit <jq filter>: changes the report. JSON is YAML, and yq's own edit can misplace the template's comments.
edit() { edit_file report.yaml "$1"; }
edit_file() { yq -o=json '.' "$1" | jq "$2" > edited && mv edited "$1"; }

# refused <file> <text>: the validator refuses the file and says why.
refused() {
  run "$SKILL/scripts/validate-retrospective.sh" "$1"
  [ "$status" -eq 1 ] || { echo "status $status: $output" >&2; return 1; }
  assert_output_has "$2"
}

# accepted <file>
accepted() {
  run "$SKILL/scripts/validate-retrospective.sh" "$1"
  [ "$output" = "$1: valid" ] || { echo "$output" >&2; return 1; }
}

# keep_stdout <command...>: runs it with standard error in err.txt, so $output is the JSON alone.
keep_stdout() { "$@" 2> err.txt; }

# --- validate-retrospective.sh

@test "validate: the template is valid" {
  run "$SKILL/scripts/validate-retrospective.sh" report.yaml
  [ "$status" -eq 0 ]
  [ "$output" = "report.yaml: valid" ]
}

@test "validate: every problem is listed with its path" {
  edit 'del(.limits) | .assessment.shape.verdict = "fine" | .missed[0].extra = 1 | .project.commit = "main" | .checks = []'
  run "$SKILL/scripts/validate-retrospective.sh" report.yaml
  [ "$status" -eq 1 ]
  assert_output_has ".limits is missing"
  assert_output_has ".assessment.shape.verdict must be one of good, mixed, poor"
  assert_output_has ".missed.0.extra is not a field of the report"
  assert_output_has ".project.commit does not match"
  assert_output_has ".checks needs at least 1 item(s)"
}

@test "validate: an unread figure is null, and a missing one is an error" {
  edit '.figures.issues.opened = null'
  run "$SKILL/scripts/validate-retrospective.sh" report.yaml
  [ "$status" -eq 0 ]
  edit 'del(.figures.issues.opened)'
  run "$SKILL/scripts/validate-retrospective.sh" report.yaml
  [ "$status" -eq 1 ]
  assert_output_has "opened is missing"
}

@test "validate: the first report has no earlier one" {
  edit '.since_last = null'
  run "$SKILL/scripts/validate-retrospective.sh" report.yaml
  [ "$status" -eq 0 ]
}

@test "validate: the allowed values come from the schema" {
  jq '.properties.assessment.properties.shape.properties.verdict.enum += ["fine"]' "$SKILL/assets/schemas/retrospective.schema.json" > other.json
  edit '.assessment.shape.verdict = "fine"'
  run "$SKILL/scripts/validate-retrospective.sh" report.yaml other.json
  [ "$status" -eq 0 ]
}

@test "validate: a schema keyword it cannot check is an error, not a pass" {
  jq '.properties.summary.maxLength = 1' "$SKILL/assets/schemas/retrospective.schema.json" > other.json
  run "$SKILL/scripts/validate-retrospective.sh" report.yaml other.json
  [ "$status" -eq 2 ]
  assert_output_has "maxLength"
}

@test "validate: no file is a usage error" {
  run "$SKILL/scripts/validate-retrospective.sh"
  [ "$status" -eq 2 ]
}

@test "validate: its checker is the one of the onboarding-report skill" {
  # Each skill is self-contained, so the checker exists twice. A fix to one has to reach the other.
  # This skill checks more rules between the checker and the lines that print the problems, so the two parts are compared.
  checker() { sed -n -e "/^known='/,/^problems=/p" -e '/^if \[ -n "$problems"/,/^echo /p' "$1" | sed 's/validate-[a-z]*:/validate:/'; }
  checker "$SKILL/scripts/validate-retrospective.sh" > here.txt
  checker "$REPO_ROOT/.agents/skills/onboarding-report/scripts/validate-report.sh" > there.txt
  assert_file_has here.txt "def check("
  assert_file_has here.txt "exit 1"
  run diff there.txt here.txt
  [ "$status" -eq 0 ]
}

# --- validate-retrospective.sh, a release review

@test "review: the template is valid, also where it lies" {
  review
  accepted review.yaml
  run "$SKILL/scripts/validate-retrospective.sh" "$SKILL/assets/templates/release-review.yaml"
  [ "$status" -eq 0 ]
}

@test "review: its own schema is used, and the full report's fields are refused" {
  review
  edit_file review.yaml '.figures = {} | del(.release)'
  refused review.yaml ".release is missing"
  assert_output_has ".figures is not a field of the report"
}

@test "review: an unknown kind is refused, null included" {
  review
  edit_file review.yaml '.kind = "sprint-review"'
  refused review.yaml ".kind"
  edit_file review.yaml '.kind = null'
  refused review.yaml ".kind"
}

@test "review: a document that is not an object is refused" {
  echo "- a" > list.yaml
  refused list.yaml "must be of type object"
}

@test "review: five issues in the next round are the most" {
  review
  edit_file review.yaml '.next_round = [range(1; 6) as $n | {action: "Action \($n)", why: "w", priority: "Low", issue: $n, decision: "proposed"}]'
  accepted review.yaml
  edit_file review.yaml '.next_round += [.next_round[0]]'
  refused review.yaml ".next_round has 6 items, and the most is 5"
}

@test "review: three new issues are the most, and one filed since still counts" {
  review
  edit_file review.yaml '.next_round = [range(1; 4) as $n | {action: "Action \($n)", why: "w", priority: "Low", issue: null, search: "words", decision: "proposed"}]'
  accepted review.yaml
  edit_file review.yaml '.next_round += [.next_round[0] | .issue = 9]'
  refused review.yaml ".next_round has 4 new issues, and the most is 3"
}

@test "review: a new issue names the search that found none" {
  review
  edit_file review.yaml '.next_round = [{action: "a", why: "w", priority: "Low", issue: null, decision: "proposed"}]'
  refused review.yaml ".next_round.0 is new, but names no search"
}

@test "review: a dropped action needs a reason" {
  review
  edit_file review.yaml '.last_round.actions[0] |= (.status = "dropped" | del(.reason, .evidence))'
  refused review.yaml ".last_round.actions.0 is dropped without a reason"
  edit_file review.yaml '.last_round.actions[0].reason = "Not worth its cost."'
  accepted review.yaml
}

@test "review: a done action needs evidence" {
  review
  edit_file review.yaml '.last_round.actions[0] |= (.status = "done" | del(.evidence))'
  refused review.yaml ".last_round.actions.0 is done without evidence"
}

@test "review: an open action of the last report that is not accounted for is refused, and a done one is not asked for" {
  review
  edit_file retrospective.yaml '.actions += [{action: "Sort the output.", why: "w", status: "open", issue: 4}, {action: "Old news.", why: "w", status: "done", issue: 3}]'
  refused review.yaml "open in retrospective.yaml and not accounted for: Sort the output."
  [[ "$output" != *"Old news."* ]]
  edit_file review.yaml '.last_round.actions += [{action: "Sort the output.", status: "open", issue: 4}]'
  accepted review.yaml
}

@test "review: an open action of the last review that is not accounted for is refused" {
  review
  mv review.yaml 2026-12-28-release-review-0.12.0.yaml
  cp "$SKILL/assets/templates/release-review.yaml" 2026-12-30-release-review-0.13.0.yaml
  edit_file 2026-12-30-release-review-0.13.0.yaml '.last_round = {report: "2026-12-28-release-review-0.12.0.yaml", actions: []}'
  refused 2026-12-30-release-review-0.13.0.yaml "not accounted for: $(yq '.next_round[0].action' "$SKILL/assets/templates/release-review.yaml")"
}

@test "review: the last report must be there, readable and another file" {
  review
  rm retrospective.yaml
  refused review.yaml "retrospective.yaml, the last report, is not beside this one"
  echo "note: not a report" > retrospective.yaml
  refused review.yaml "the open actions of retrospective.yaml could not be read"
  : > retrospective.yaml
  refused review.yaml "the open actions of retrospective.yaml could not be read"
  edit_file review.yaml '.last_round.report = "review.yaml"'
  refused review.yaml "names itself as the last report"
  edit_file review.yaml '.last_round.report = "../retrospective.yaml"'
  refused review.yaml ".last_round.report does not match"
}

@test "review: a newer report in the folder than the one it names is refused, and so is naming none" {
  review
  mv retrospective.yaml 2026-12-01-retrospective.yaml
  mv review.yaml 2026-12-28-release-review-0.12.0.yaml
  edit_file 2026-12-28-release-review-0.12.0.yaml '.last_round.report = "2026-12-01-retrospective.yaml"'
  accepted 2026-12-28-release-review-0.12.0.yaml
  cp 2026-12-01-retrospective.yaml 2026-12-27-retrospective.yaml
  refused 2026-12-28-release-review-0.12.0.yaml "2026-12-27-retrospective.yaml is newer than the last report it names"
  rm 2026-12-27-retrospective.yaml
  edit_file 2026-12-28-release-review-0.12.0.yaml '.last_round = null'
  refused 2026-12-28-release-review-0.12.0.yaml "2026-12-01-retrospective.yaml is newer than the last report it names"
}

@test "review: the first review names no report, and a later file does not change a valid one" {
  review
  mv review.yaml 2026-12-28-release-review-0.12.0.yaml
  edit_file 2026-12-28-release-review-0.12.0.yaml '.last_round = null'
  cp report.yaml 2026-12-28-retrospective.yaml
  cp report.yaml 2027-01-05-retrospective.yaml
  accepted 2026-12-28-release-review-0.12.0.yaml
}

# --- validate-retrospective.sh, what the full report gained

@test "validate: a full report accepts dropped with a reason, and refuses it without" {
  edit '.actions[0].status = "dropped"'
  refused report.yaml ".actions.0 is dropped without a reason"
  edit '.actions[0].reason = "The owner decided against it."'
  accepted report.yaml
  run "$SKILL/scripts/render-retrospective.sh" report.yaml
  assert_output_has "| dropped: The owner decided against it. |"
}

@test "validate: a full report whose last one is a full report is not asked to repeat its actions" {
  cp report.yaml 2026-12-27-retrospective.yaml
  edit '.actions = []'
  mv report.yaml 2027-01-05-retrospective.yaml
  accepted 2027-01-05-retrospective.yaml
}

@test "validate: a full report after a review names it and accounts for its open actions" {
  review
  mv review.yaml 2026-12-28-release-review-0.12.0.yaml
  mv report.yaml 2027-01-05-retrospective.yaml
  refused 2027-01-05-retrospective.yaml "2026-12-28-release-review-0.12.0.yaml is newer than the last report it names"
  edit_file 2027-01-05-retrospective.yaml '.since_last.report = "2026-12-28-release-review-0.12.0.yaml"'
  refused 2027-01-05-retrospective.yaml "open in 2026-12-28-release-review-0.12.0.yaml and not accounted for"
  "$SKILL/scripts/open-actions.sh" 2026-12-28-release-review-0.12.0.yaml > open.json
  yq -o=json '.' 2027-01-05-retrospective.yaml | jq --slurpfile o open.json '.actions += ($o[0] | map(.why = "Carried over."))' > carried
  mv carried 2027-01-05-retrospective.yaml
  accepted 2027-01-05-retrospective.yaml
}

# --- open-actions.sh

@test "open actions: a full report gives those that are open" {
  edit '.actions += [{action: "b", why: "w", status: "done", issue: 3}, {action: "c", why: "w", status: "dropped", reason: "r", issue: null}]'
  run "$SKILL/scripts/open-actions.sh" report.yaml
  [ "$status" -eq 0 ]
  jq -e '. == [{action: "Upgrade one consumer to the latest release.", status: "open", issue: null}]' <<<"$output"
}

@test "open actions: a review gives its next round and what is still open, each once, without the declined" {
  review
  edit_file review.yaml '.next_round = [
      {action: "approved", issue: 5, decision: "approved"}, {action: "unanswered", issue: null, decision: "proposed"},
      {action: "refused", issue: 6, decision: "declined"}]
    | .last_round.actions = [{action: "approved", status: "open", issue: null}, {action: "reworded", status: "open", issue: 5},
      {action: "still open", status: "open", issue: 7}, {action: "finished", status: "done", issue: 8}]'
  run "$SKILL/scripts/open-actions.sh" review.yaml
  [ "$status" -eq 0 ]
  jq -e 'map(.action) == ["approved", "unanswered", "still open"]' <<<"$output"
}

@test "open actions: a file that is not a report fails and prints no list" {
  for text in "" "note: x" "kind: other" "actions: [{action: a}]" "kind: release-review" "a: [" ; do
    printf '%s\n' "$text" > other.yaml
    run keep_stdout "$SKILL/scripts/open-actions.sh" other.yaml
    [ "$status" -eq 1 ]
    [ -z "$output" ]
  done
  run "$SKILL/scripts/open-actions.sh"
  [ "$status" -eq 2 ]
}

# --- render-retrospective.sh

@test "render: every section is there, and an issue is a link" {
  run "$SKILL/scripts/render-retrospective.sh" report.yaml
  [ "$status" -eq 0 ]
  for part in "## Act now" "## Recommended actions" "## Figures" "## Security settings" "## Consumers" "## What went right" \
    "## What was missed" "## What to improve" "## Shape: good" "## Health: mixed" "## Quality: good" "## Checks" \
    "## Since the last report" "## Limits" "[#1](https://github.com/example-owner/example-repo/issues/1)"; do
    assert_output_has "$part"
  done
}

@test "render: an unread figure reads unknown, and an empty list says so" {
  edit '.figures.releases.published = null | .act_now = [] | .since_last = null'
  run "$SKILL/scripts/render-retrospective.sh" report.yaml
  [ "$status" -eq 0 ]
  assert_output_has "| Releases: published | unknown |"
  assert_output_has $'## Act now\n\nNothing.'
  assert_output_has "This is the first report."
}

@test "render: a pipe in a cell does not break the table" {
  edit '.checks[0].detail = "a | b"'
  run "$SKILL/scripts/render-retrospective.sh" report.yaml
  assert_output_has 'a \| b |'
}

@test "render: an invalid report is refused and nothing is rendered" {
  edit 'del(.summary)'
  run keep_stdout "$SKILL/scripts/render-retrospective.sh" report.yaml
  [ "$status" -eq 1 ]
  [ -z "$output" ]
  assert_file_has err.txt ".summary is missing"
}

@test "render: a review answers its four questions" {
  review
  run "$SKILL/scripts/render-retrospective.sh" review.yaml
  [ "$status" -eq 0 ]
  for part in "# Review of v0.12.0" "## Did the last round work?" "## Did v0.11.0 reach the consumers?" "## What broke" \
    "## Next round" "## Limits" "[#1](https://github.com/example-owner/example-repo/issues/1)"; do
    assert_output_has "$part"
  done
}

@test "render: whether a release reached a consumer is compared as numbers" {
  review
  edit_file review.yaml '.consumers = [
    {repository: "o/older", state: "adopted", version: "0.9.0"}, {repository: "o/same", state: "adopted", version: "0.11.0"},
    {repository: "o/newer", state: "adopted", version: "v0.12.0"}, {repository: "o/early", state: "adopted", version: "0.11.0-rc.1"},
    {repository: "o/none", state: "not-adopted", version: null}, {repository: "o/down", state: "unknown", version: null}]'
  run "$SKILL/scripts/render-retrospective.sh" review.yaml
  [ "$status" -eq 0 ]
  assert_output_has "| o/older | 0.9.0 | no |"
  assert_output_has "| o/same | 0.11.0 | yes |"
  assert_output_has "| o/newer | v0.12.0 | yes |"
  assert_output_has "| o/early | 0.11.0-rc.1 | no |"
  assert_output_has "| o/none | none | not adopted |"
  assert_output_has "| o/down | unknown | unknown |"
  assert_output_has "It reached 2 of 4 adopters; 1 could not be read."
}

@test "render: a first review with nothing broken and no earlier release says so" {
  review
  edit_file review.yaml '.last_round = null | .broke = [] | .release.previous = null | .next_round = []'
  run "$SKILL/scripts/render-retrospective.sh" review.yaml
  [ "$status" -eq 0 ]
  assert_output_has "This is the first report."
  assert_output_has "There is no earlier minor release."
  assert_output_has $'## What broke\n\nNothing found.'
}

# --- recheck-issues.sh

@test "recheck: a review's next round needs open issues, and a declined or dropped one may have either" {
  review
  edit_file review.yaml '.next_round = [{action: "a", issue: 1, decision: "proposed"}, {action: "b", issue: 2, decision: "declined"}]
    | .last_round.actions = [{action: "c", status: "dropped", issue: 3}] | .broke = []'
  stub gh 'case "$2" in */issues/1) echo open ;; *) echo closed ;; esac'
  run "$SKILL/scripts/recheck-issues.sh" review.yaml
  [ "$status" -eq 0 ]
  stub gh 'echo closed'
  run "$SKILL/scripts/recheck-issues.sh" review.yaml
  [ "$status" -eq 1 ]
  assert_output_has "#1 is closed, but the report says open"
}

@test "recheck: an action of a review's last round is checked, and a first review has none" {
  review
  edit_file review.yaml '.last_round.actions = [{action: "c", status: "done", issue: 3}] | .next_round = [] | .broke = []'
  stub gh 'echo open'
  run "$SKILL/scripts/recheck-issues.sh" review.yaml
  [ "$status" -eq 1 ]
  assert_output_has "#3 is open, but the report says done"
  edit_file review.yaml '.last_round = null'
  run "$SKILL/scripts/recheck-issues.sh" review.yaml
  [ "$status" -eq 0 ]
}

@test "recheck: a report whose lists cannot be read fails" {
  edit 'del(.missed)'
  stub gh 'echo open'
  run "$SKILL/scripts/recheck-issues.sh" report.yaml
  [ "$status" -ne 0 ]
}

@test "recheck: matching states pass, and numbers in the text are read too" {
  edit '.summary = "See #7 and #1."'
  stub gh 'case "$2" in */issues/1 | */issues/7) echo open ;; *) exit 99 ;; esac'
  run "$SKILL/scripts/recheck-issues.sh" report.yaml
  [ "$status" -eq 0 ]
  assert_output_has "#1 open"
  assert_output_has "#7 open"
  assert_called "repos/example-owner/example-repo/issues/7"
}

@test "recheck: an open finding whose issue has closed fails" {
  stub gh 'echo closed'
  run "$SKILL/scripts/recheck-issues.sh" report.yaml
  [ "$status" -eq 1 ]
  assert_output_has "#1 is closed, but the report says open"
}

@test "recheck: an issue that cannot be read fails" {
  stub gh 'exit 1'
  run "$SKILL/scripts/recheck-issues.sh" report.yaml
  [ "$status" -eq 1 ]
  assert_output_has "#1 could not be read"
}

@test "recheck: no file is a usage error" {
  run "$SKILL/scripts/recheck-issues.sh"
  [ "$status" -eq 2 ]
}

# --- compare-figures.sh

@test "compare: a figure shows before, now and the change" {
  cp report.yaml old.yaml
  edit '.figures.releases.published = 30 | .figures.issues.open_now = 90 | .figures.issues.opened = null'
  run "$SKILL/scripts/compare-figures.sh" old.yaml report.yaml
  [ "$status" -eq 0 ]
  assert_output_has "| releases.published | 26 | 30 | +4 |"
  assert_output_has "| issues.open_now | 99 | 90 | -9 |"
  assert_output_has "| issues.opened | 453 | unknown | unknown |"
  assert_output_has "2026-11-07 to 2026-12-27"
}

@test "compare: an invalid report is refused" {
  cp report.yaml old.yaml
  edit 'del(.figures)'
  run "$SKILL/scripts/compare-figures.sh" old.yaml report.yaml
  [ "$status" -eq 1 ]
  assert_output_has ".figures is missing"
}

@test "compare: a release review has no figures and is refused, first or second" {
  review
  for pair in "review.yaml report.yaml" "report.yaml review.yaml"; do
    # shellcheck disable=SC2086 # two file names
    run "$SKILL/scripts/compare-figures.sh" $pair
    [ "$status" -eq 1 ]
    assert_output_has "review.yaml is a release review, which has no figures"
  done
}

# --- consumer-versions.sh

@test "consumers: the version is read from any config location" {
  stub gh 'case "$*" in
    "api repos/o/new --silent" | "api repos/o/old --silent") ;;
    *repos/o/new/contents/.scaffold/config.pkl*) echo "amends \"package://x/pantheon-scaffold@0.12.0::sha256:ab#/Config.pkl\"" ;;
    *repos/o/old/contents/scaffold.pkl*) echo "amends \"package://x/pantheon-scaffold@0.4.2#/Config.pkl\"" ;;
    *) echo "gh: Not Found (HTTP 404)" >&2; exit 1 ;;
  esac'
  run keep_stdout "$SKILL/scripts/consumer-versions.sh" o/new o/old
  [ "$status" -eq 0 ]
  jq -e '. == [{repository:"o/new",state:"adopted",version:"0.12.0"},{repository:"o/old",state:"adopted",version:"0.4.2"}]' <<<"$output"
}

@test "consumers: no config is not adopted" {
  stub gh 'case "$*" in "api repos/o/none --silent") ;; *) echo "gh: Not Found (HTTP 404)" >&2; exit 1 ;; esac'
  run keep_stdout "$SKILL/scripts/consumer-versions.sh" o/none
  jq -e '.[0] == {repository:"o/none",state:"not-adopted",version:null}' <<<"$output"
}

@test "consumers: a failed read is unknown, not a missing config" {
  stub gh 'case "$*" in "api repos/o/down --silent") ;; *) echo "gh: HTTP 502" >&2; exit 1 ;; esac'
  run keep_stdout "$SKILL/scripts/consumer-versions.sh" o/down
  jq -e '.[0].state == "unknown"' <<<"$output"
  assert_file_has err.txt "o/down"
}

@test "consumers: a repository that cannot be seen is unknown" {
  stub gh 'echo "gh: Not Found (HTTP 404)" >&2; exit 1'
  run keep_stdout "$SKILL/scripts/consumer-versions.sh" o/hidden
  jq -e '.[0].state == "unknown"' <<<"$output"
}

# --- collect-figures.sh

# project: a small repository with one module, one test file, one Builtin, one workflow and two ADRs.
project() {
  new_repo
  write_file crates/a/src/lib.rs $'fn a() -> Result<(), String> {}\nfn b() {}\n\n#[cfg(test)]\nmod tests {\n}'
  write_file crates/a/tests/t.rs $'fn t() -> Result<(), String> {}\nfn u() {}'
  write_file pkl/Builtins/one/Builtin.pkl x
  write_file .github/workflows/ci.yml x
  write_file docs/adr/0001-a.md '- **Status:** Accepted'
  write_file docs/adr/0002-b.md '- **Status:** Proposed'
  commit_all files
}

# answers: a gh that answers every read. FAIL, when set, is a pattern of calls that fail.
answers() {
  export FAIL="${1:-no such call}"
  stub gh 'case "$*" in *$FAIL*) echo "gh: HTTP 502" >&2; exit 1 ;; esac
  case "$*" in
    *"is:merged review:none"*) echo 1 ;;
    *"is:merged"*) echo 2 ;;
    *"is:issue created:"*) echo 9 ;;
    *"api"*"reason:completed"*) echo 2 ;;
    *"not planned"*) echo 1 ;;
    *"is:issue is:open"*) echo 5 ;;
    "pr list"*) echo "[{\"title\":\"feat(x)!: a\",\"createdAt\":\"2026-12-01T00:00:00Z\",\"mergedAt\":\"2026-12-01T01:00:00Z\"},{\"title\":\"fix: b\",\"createdAt\":\"2026-12-01T00:00:00Z\",\"mergedAt\":\"2026-12-01T05:00:00Z\"}]" ;;
    "issue list"*) echo "[{\"body\":\"- [x] a\\n- [ ] b\"},{\"body\":\"no list\"}]" ;;
    *status=failure*) echo 7 ;;
    *status=startup_failure*) echo 0 ;;
    *releases/latest*) echo v1.0.0 ;;
    *releases*) printf "%s\n" "[\"2026-12-05T00:00:00Z\",false]" "[\"2026-12-06T00:00:00Z\",true]" "[\"2025-01-01T00:00:00Z\",false]" ;;
    *cache/usage*) echo 11078439159 ;;
    *private-vulnerability-reporting*) echo false ;;
    "api repos/owner/name"*) echo "{\"secret_scanning\":{\"status\":\"disabled\"},\"dependabot_security_updates\":{\"status\":\"enabled\"}}" ;;
    *) echo "unstubbed gh call: $*" >&2; exit 99 ;;
  esac'
}

@test "collect: every figure is read" {
  project
  answers
  run keep_stdout "$SKILL/scripts/collect-figures.sh" 2026-12-01 2026-12-27
  [ "$status" -eq 0 ]
  jq -e '.figures == {
    pull_requests: {merged:2,breaking:1,without_review_decision:1,median_hours_to_merge:1,p90_hours_to_merge:1},
    issues: {opened:9,completed:2,not_planned:1,open_now:5,completed_with_checklist:1,completed_with_unticked_box:1},
    releases: {published:2,still_prerelease:1},
    workflow_runs: {failed:7,never_started:0},
    code: {rust_production_lines:4,rust_test_lines:4,largest_module_lines:4,plain_text_errors:1,builtins:1,workflows:1,adrs:2,adrs_proposed:1},
    actions_cache_gb: 11.1}' <<<"$output"
  jq -e '.settings == {secret_scanning:"disabled",push_protection:null,dependabot_security_updates:"enabled",private_vulnerability_reporting:"disabled"}' <<<"$output"
  jq -e '.latest_release == "v1.0.0" and .project.period.from == "2026-12-01" and (.project.commit | length) == 40' <<<"$output"
}

@test "collect: the output fits the report's schema" {
  project
  answers
  keep_stdout "$SKILL/scripts/collect-figures.sh" 2026-12-01 2026-12-27 > figures.json
  yq -o=json '.' "$WORK/report.yaml" | jq --slurpfile f figures.json '. * $f[0]' > merged.yaml
  run "$SKILL/scripts/validate-retrospective.sh" merged.yaml
  [ "$status" -eq 0 ]
}

@test "collect: a failed read is null and named, never zero" {
  project
  answers "status=failure"
  run keep_stdout "$SKILL/scripts/collect-figures.sh" 2026-12-01 2026-12-27
  [ "$status" -eq 0 ]
  jq -e '.figures.workflow_runs == {failed:null,never_started:0}' <<<"$output"
  assert_file_has err.txt "failed workflow runs"
}

@test "collect: a list shorter than its count is partial, so its figures are null" {
  project
  answers
  sed -i.bak 's/"is:merged"\*) echo 2/"is:merged"*) echo 1500/' "$STUBS/gh"
  run keep_stdout "$SKILL/scripts/collect-figures.sh" 2026-12-01 2026-12-27
  jq -e '.figures.pull_requests | .merged == 1500 and .breaking == null and .median_hours_to_merge == null' <<<"$output"
  assert_file_has err.txt "2 of 1500"
}

@test "collect: a date in another form is a usage error" {
  project
  run "$SKILL/scripts/collect-figures.sh" 01-12-2026 27-12-2026
  [ "$status" -eq 2 ]
}
