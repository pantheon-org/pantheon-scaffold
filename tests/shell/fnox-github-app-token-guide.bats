#!/usr/bin/env bats
# shellcheck disable=SC2016,SC2154,SC1007
#
# Tests the script that docs/guides/fnox-github-app-token.md ships (a mise file task). The script is cut out of the guide,
# so the guide cannot drift from a working script. It runs with the real fnox and age; only `gh` is stubbed. Nothing here
# needs the network, and a private $HOME keeps every test away from the machine's fnox and age files. The interactive
# prompt needs a terminal and is not tested here. Real providers other than age (1Password, a keychain, a cloud store)
# are not tested either: fnox's `plain` provider, which stores clear text and needs --allow-plain, stands in for one.
# See tests/shell/README.md.

GUIDE="$BATS_TEST_DIRNAME/../../docs/guides/fnox-github-app-token.md"

setup_file() {
  local tool missing=""
  for tool in fnox age age-keygen; do
    command -v "$tool" > /dev/null 2>&1 || missing="$missing $tool"
  done
  if [ -n "$missing" ]; then
    # On GitHub Actions a missing tool is a lost pin, not a reason to skip: fail every test of the file.
    if [ "${GITHUB_ACTIONS:-}" = true ]; then
      echo "the guide script tests need$missing, which mise pins in mise.toml" >&2
      return 1
    fi
    export TOOLS_MISSING="$missing"
  fi
  # Resolved here, before the tests move $HOME, so a mise shim is never looked up under a private home.
  export GUIDE_FNOX_DIR GUIDE_AGE_DIR
  GUIDE_FNOX_DIR="$(dirname "$(command -v fnox)")"
  GUIDE_AGE_DIR="$(dirname "$(command -v age-keygen)")"
}

setup() {
  load test_helper
  [ -z "${TOOLS_MISSING:-}" ] || skip "needs${TOOLS_MISSING} (mise install)"
  common_setup
  local v
  for v in $(compgen -e | grep -E '^(FNOX|MISE|XDG)_' || true); do unset "$v"; done
  PATH="$STUBS:$GUIDE_FNOX_DIR:$GUIDE_AGE_DIR:$PATH"
  PROJ="$WORK/proj"
  GLOBAL="$HOME/.config/fnox/config.toml"
  AGE_KEY="$HOME/.config/fnox/age.txt"
  mkdir -p "$PROJ"
  # mise runs a file task from $HOME and passes the caller's directory in MISE_ORIGINAL_CWD; tests do the same
  export MISE_ORIGINAL_CWD="$PROJ"
  install_gh_stub
  extract_script
  cd "$PROJ" || return 1
}

teardown() {
  [ -z "${TOOLS_MISSING:-}" ] || return 0
  # the task must never write into the repository
  [ ! -e "$REPO_ROOT/fnox.toml" ]
}

# The script is the one fenced block of the guide whose first line is the indented shebang. The block sits in a list item,
# so every line carries 3 leading spaces, which are removed; tabs stay.
extract_script() {
  [ "$(grep -c '^   #!/usr/bin/env bash$' "$GUIDE")" -eq 1 ]
  awk '
    /^   #!\/usr\/bin\/env bash$/ { p = 1 }
    p && /^   ```$/ { exit }
    p { if ($0 != "" && substr($0, 1, 3) != "   ") bad = 1; sub(/^   /, ""); print }
    END { exit bad }' "$GUIDE" > "$WORK/generate"
  [ -s "$WORK/generate" ]
}

# A stand-in for `gh`: it answers `gh token --version`, and for `gh token generate` it records the key file it was given
# (path, mode, content) and prints a fixed token that differs on every call. STUB_FAIL makes the generation fail.
install_gh_stub() {
  stub gh '
if [ "$1 $2" = "token --version" ]; then echo "gh-token version stub"; exit 0; fi
if [ "$1 $2" = "token generate" ]; then
  key=""; prev=""
  for a in "$@"; do [ "$prev" = "--key" ] && key="$a"; prev="$a"; done
  n=$(( $(cat "$STUB_DIR/n" 2> /dev/null || echo 0) + 1 )); echo "$n" > "$STUB_DIR/n"
  { stat -c %a "$key" 2> /dev/null || stat -f %Lp "$key"; } > "$STUB_DIR/keymode"
  echo "$key" > "$STUB_DIR/keypath"
  cp "$key" "$STUB_DIR/keycopy"
  [ -z "${STUB_FAIL:-}" ] || exit 1
  printf "ghs_FAKETOKEN%020d" "$n"
  exit 0
fi
exit 99'
}

make_pem() { # make_pem <file> <label>: a fake multi-line private key with a trailing newline
  {
    echo "-----BEGIN RSA PRIVATE KEY-----"
    echo "FAKEKEYBODY-$2-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
    echo "SECONDLINE-$2-BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB"
    echo "-----END RSA PRIVATE KEY-----"
  } > "$1"
}

mode_of() { stat -c %a "$1" 2> /dev/null || stat -f %Lp "$1"; }

task() { run bash "$WORK/generate" "$@" < /dev/null; }

fget() { # fget <config> <name>
  fnox get -c "$1" --no-daemon --non-interactive "$2"
}

first_run() { # first_run [extra flags]: the age route, with the App values given as flags
  make_pem "$WORK/key.pem" one
  task --app-id 111 --installation-id 222 --key-file "$WORK/key.pem" "$@"
}

define_plain_provider() { # define_plain_provider <name> [section]: a provider of type plain in the global config
  mkdir -p "$(dirname "$GLOBAL")"
  if [ "${2:-}" = section ]; then
    printf '[providers.%s]\ntype = "plain"\n\n[secrets]\n' "$1" > "$GLOBAL"
  else
    printf '[providers]\n%s = { type = "plain" }\n\n[secrets]\n' "$1" > "$GLOBAL"
  fi
}

# --- the guide -------------------------------------------------------------------------------------------------------

@test "guide script: the guide holds exactly one script block, with a mise task header" {
  [ -s "$WORK/generate" ]
  head -n 1 "$WORK/generate" | grep -q '^#!/usr/bin/env bash$'
  grep -q '^#MISE description=' "$WORK/generate"
  grep -q '^#MISE alias="gh:gen"$' "$WORK/generate"
}

@test "guide script: the task header pins the same fnox and age versions as mise.toml" {
  local want_fnox want_age
  want_fnox="$(sed -n 's/^fnox = "\([^"]*\)".*/\1/p' "$REPO_ROOT/mise.toml")"
  want_age="$(sed -n 's/^age = "\([^"]*\)".*/\1/p' "$REPO_ROOT/mise.toml")"
  [ -n "$want_fnox" ] && [ -n "$want_age" ]
  grep -qF "#MISE tools={ fnox = \"$want_fnox\", age = \"$want_age\" }" "$WORK/generate"
}

@test "guide: covers an existing fnox setup and the native github-app lease permission filter" {
  local phrase
  for phrase in 'type = "github-app"' 'issue_types = "write"' 'issue_fields = "read"' 'Resource not accessible by integration' '--provider <name>'; do
    grep -qF -- "$phrase" "$GUIDE" || {
      echo "guide lacks: $phrase" >&2
      return 1
    }
  done
}

@test "guide: explains the age key that an older fnox cannot read" {
  local phrase
  for phrase in 'Failed to parse age identity' 'AGE-SECRET-KEY-PQ-1' 'mise run gh-token:generate'; do
    grep -qF -- "$phrase" "$GUIDE" || {
      echo "guide lacks: $phrase" >&2
      return 1
    }
  done
}

# --- the age route (the default) -------------------------------------------------------------------------------------

@test "guide script: with no terminal and no flags it asks for nothing and stops" {
  task
  [ "$status" -ne 0 ]
  assert_output_has "no terminal"
  refute_called "token generate"
}

@test "guide script: a first run stores the App values and the token, and keeps every secret out of arguments and output" {
  first_run
  [ "$status" -eq 0 ]
  [ "$(fget "$GLOBAL" GITHUB_APP_ID)" = "111" ]
  [ "$(fget "$GLOBAL" GITHUB_APP_INSTALLATION_ID)" = "222" ]
  fget "$GLOBAL" GITHUB_APP_PRIVATE_KEY > "$WORK/key.back"
  cmp -s "$WORK/key.pem" "$WORK/key.back"
  [ "$(fget "$PROJ/fnox.toml" GH_TOKEN)" = "ghs_FAKETOKEN00000000000000000001" ]
  # the key reached gh as a file, 0600, with the right content, and the file is gone afterwards
  [ "$(cat "$STUB_DIR/keymode")" = "600" ]
  cmp -s "$WORK/key.pem" "$STUB_DIR/keycopy"
  [ ! -e "$(cat "$STUB_DIR/keypath")" ]
  assert_called "gh token generate --app-id 111 --installation-id 222 --key "
  refute_called "FAKEKEYBODY"
  [[ "$output" != *FAKEKEYBODY* ]]
  [[ "$output" != *ghs_FAKETOKEN* ]]
  refute_file_has "$GLOBAL" FAKEKEYBODY
  refute_file_has "$PROJ/fnox.toml" ghs_FAKETOKEN
  [ "$(mode_of "$AGE_KEY")" = "600" ]
}

@test "guide script: a second run asks for nothing, replaces the token and changes nothing else" {
  first_run
  [ "$status" -eq 0 ]
  cp "$GLOBAL" "$WORK/global.copy"
  cp "$PROJ/fnox.toml" "$WORK/proj.copy"
  task
  [ "$status" -eq 0 ]
  cmp -s "$GLOBAL" "$WORK/global.copy"
  [ "$(grep -c '^GH_TOKEN' "$PROJ/fnox.toml")" -eq 1 ]
  [ "$(fget "$PROJ/fnox.toml" GH_TOKEN)" = "ghs_FAKETOKEN00000000000000000002" ]
  [ "$(diff "$WORK/proj.copy" "$PROJ/fnox.toml" | grep -c '^>')" -eq 1 ]
}

@test "guide script: a failing generator fails the task and keeps the stored token" {
  first_run
  [ "$status" -eq 0 ]
  STUB_FAIL=1 task
  [ "$status" -ne 0 ]
  assert_output_has "left unchanged"
  [ "$(fget "$PROJ/fnox.toml" GH_TOKEN)" = "ghs_FAKETOKEN00000000000000000001" ]
}

@test "guide script: --reset replaces the stored App values and the key" {
  first_run
  [ "$status" -eq 0 ]
  make_pem "$WORK/key2.pem" two
  task --reset --app-id 333 --installation-id 444 --key-file "$WORK/key2.pem"
  [ "$status" -eq 0 ]
  [ "$(fget "$GLOBAL" GITHUB_APP_ID)" = "333" ]
  fget "$GLOBAL" GITHUB_APP_PRIVATE_KEY > "$WORK/key2.back"
  cmp -s "$WORK/key2.pem" "$WORK/key2.back"
  [ "$(grep -c '^GITHUB_APP_PRIVATE_KEY' "$GLOBAL")" -eq 1 ]
}

@test "guide script: --provider age behaves as the default" {
  first_run --provider age
  [ "$status" -eq 0 ]
  [ "$(fget "$GLOBAL" GITHUB_APP_ID)" = "111" ]
}

@test "guide script: a config left without its age key file is refused and no key is created" {
  first_run
  [ "$status" -eq 0 ]
  rm "$AGE_KEY"
  task
  [ "$status" -ne 0 ]
  assert_output_has "age key file is missing"
  [ ! -e "$AGE_KEY" ]
}

@test "guide script: an existing non-age config stops the default age route naming the provider and --provider, and is used with --provider" {
  define_plain_provider keychain section
  cp "$GLOBAL" "$WORK/global.copy"
  make_pem "$WORK/key.pem" one
  task --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -ne 0 ]
  assert_output_has "provider"
  assert_output_has "keychain"
  assert_output_has "--provider keychain"
  [ ! -e "$AGE_KEY" ]
  cmp -s "$WORK/global.copy" "$GLOBAL"
  refute_called "token generate"
  task --provider keychain --allow-plain --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -eq 0 ]
  [ "$(grep -c '^\[providers' "$GLOBAL")" -eq "$(grep -c '^\[providers' "$WORK/global.copy")" ]
  [ "$(fget "$GLOBAL" GITHUB_APP_ID)" = "111" ]
}

@test "guide script: a file that is not a PEM key, a missing file and a non-numeric id are refused and nothing is stored" {
  echo "not a key" > "$WORK/notkey.pem"
  task --app-id 1 --installation-id 2 --key-file "$WORK/notkey.pem"
  [ "$status" -ne 0 ]
  assert_output_has "not a PEM"
  task --app-id 1 --installation-id 2 --key-file "$WORK/missing.pem"
  [ "$status" -ne 0 ]
  assert_output_has "cannot read"
  task --app-id abc --installation-id 2 --key-file "$WORK/notkey.pem"
  [ "$status" -ne 0 ]
  assert_output_has "is a number"
  refute_file_has "$GLOBAL" GITHUB_APP
  refute_called "token generate"
}

@test "guide script: an existing fnox.toml without the age provider is reported and not edited" {
  printf '[secrets]\n' > "$PROJ/fnox.toml"
  first_run
  [ "$status" -ne 0 ]
  assert_output_has "has no 'age' provider"
  [ "$(cat "$PROJ/fnox.toml")" = "[secrets]" ]
}

@test "guide script: the token goes to MISE_ORIGINAL_CWD, not to the directory the task runs in" {
  mkdir -p "$WORK/elsewhere"
  make_pem "$WORK/key.pem" one
  cd "$WORK/elsewhere"
  task --app-id 1 --installation-id 2 --key-file "$WORK/key.pem"
  [ "$status" -eq 0 ]
  [ -f "$PROJ/fnox.toml" ]
  [ ! -e "$WORK/elsewhere/fnox.toml" ]
}

# --- another provider ------------------------------------------------------------------------------------------------

@test "guide script: another provider needs no age tool, creates no age key and reads the project token back with fnox exec" {
  define_plain_provider vault
  # a PATH with fnox and the gh stub but without age, so a use of age would fail
  local safe="$STUBS:$GUIDE_FNOX_DIR:/usr/bin:/bin"
  ! PATH="$safe" command -v age-keygen > /dev/null || skip "age-keygen is in /usr/bin or /bin on this machine"
  make_pem "$WORK/key.pem" one
  cp "$GLOBAL" "$WORK/global.before"
  PATH="$safe" run bash "$WORK/generate" --provider vault --allow-plain --app-id 111 --installation-id 222 --key-file "$WORK/key.pem" < /dev/null
  [ "$status" -eq 0 ]
  [ ! -e "$AGE_KEY" ]
  [ "$(fget "$GLOBAL" GITHUB_APP_ID)" = "111" ]
  fget "$GLOBAL" GITHUB_APP_PRIVATE_KEY > "$WORK/key.back"
  cmp -s "$WORK/key.pem" "$WORK/key.back"
  [ "$(grep -c '^\[providers' "$GLOBAL")" -eq "$(grep -c '^\[providers' "$WORK/global.before")" ]
  # the project file holds only [secrets] and the token entry
  [ "$(grep -c . "$PROJ/fnox.toml")" -eq 2 ]
  [ "$(head -n 1 "$PROJ/fnox.toml")" = "[secrets]" ]
  [ "$(cd "$PROJ" && fnox exec --no-daemon -- sh -c 'echo "$GH_TOKEN"')" = "ghs_FAKETOKEN00000000000000000001" ]
  mkdir -p "$PROJ/sub/dir"
  [ "$(cd "$PROJ/sub/dir" && fnox exec --no-daemon -- sh -c 'echo "$GH_TOKEN"')" = "ghs_FAKETOKEN00000000000000000001" ]
}

@test "guide script: another provider, a second run replaces the token and the project file changes by one line" {
  define_plain_provider vault
  make_pem "$WORK/key.pem" one
  task --provider vault --allow-plain --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -eq 0 ]
  cp "$PROJ/fnox.toml" "$WORK/proj.copy"
  task --provider vault --allow-plain
  [ "$status" -eq 0 ]
  [ "$(diff "$WORK/proj.copy" "$PROJ/fnox.toml" | grep -c '^>')" -eq 1 ]
  [ "$(fget "$PROJ/fnox.toml" GH_TOKEN)" = "ghs_FAKETOKEN00000000000000000002" ]
}

@test "guide script: a provider defined in section style is found" {
  define_plain_provider vault section
  make_pem "$WORK/key.pem" one
  task --provider vault --allow-plain --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -eq 0 ]
  [ "$(fget "$GLOBAL" GITHUB_APP_ID)" = "111" ]
}

@test "guide script: --reset works with another provider" {
  define_plain_provider vault
  make_pem "$WORK/key.pem" one
  task --provider vault --allow-plain --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -eq 0 ]
  make_pem "$WORK/key2.pem" two
  task --provider vault --allow-plain --reset --app-id 333 --installation-id 444 --key-file "$WORK/key2.pem"
  [ "$status" -eq 0 ]
  [ "$(fget "$GLOBAL" GITHUB_APP_ID)" = "333" ]
}

@test "guide script: a clear-text provider is refused without --allow-plain, in both layouts, and nothing is stored" {
  make_pem "$WORK/key.pem" one
  define_plain_provider vault
  task --provider vault --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -ne 0 ]
  assert_output_has "clear text"
  define_plain_provider vault section
  task --provider vault --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -ne 0 ]
  assert_output_has "clear text"
  refute_file_has "$GLOBAL" GITHUB_APP
  [ ! -e "$PROJ/fnox.toml" ]
  refute_called "token generate"
}

@test "guide script: a provider that is not defined, or only shares its name with a secret, is refused and nothing is stored" {
  make_pem "$WORK/key.pem" one
  define_plain_provider vault
  task --provider missing --allow-plain --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -ne 0 ]
  assert_output_has "does not define a provider named 'missing'"
  printf '[providers]\nvault = { type = "plain" }\n\n[secrets]\nnamesake = { provider = "vault", value = "x" }\n' > "$GLOBAL"
  task --provider namesake --allow-plain --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -ne 0 ]
  assert_output_has "does not define a provider named 'namesake'"
  refute_file_has "$GLOBAL" GITHUB_APP
  [ ! -e "$PROJ/fnox.toml" ]
  refute_called "token generate"
}

@test "guide script: provider names that are empty, start with a dash or hold other characters are refused" {
  make_pem "$WORK/key.pem" one
  define_plain_provider vault
  local name
  for name in "" "-x" "--reset" "a b" "a/b" "a.b" "a*b"; do
    task --provider "$name" --allow-plain --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
    [ "$status" -ne 0 ]
  done
  run bash "$WORK/generate" --provider < /dev/null
  [ "$status" -ne 0 ]
  assert_output_has "--provider needs a value"
  refute_file_has "$GLOBAL" GITHUB_APP
  refute_called "token generate"
}

@test "guide script: another provider with no global fnox config is refused and creates no file" {
  make_pem "$WORK/key.pem" one
  task --provider vault --allow-plain --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -ne 0 ]
  assert_output_has "not found"
  [ ! -e "$GLOBAL" ]
  [ ! -e "$AGE_KEY" ]
  [ ! -e "$PROJ/fnox.toml" ]
}

@test "guide script: another provider is refused while XDG_CONFIG_HOME or FNOX_CONFIG_DIR is set" {
  make_pem "$WORK/key.pem" one
  define_plain_provider vault
  XDG_CONFIG_HOME="$WORK/xdg" task --provider vault --allow-plain --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -ne 0 ]
  assert_output_has "XDG_CONFIG_HOME or FNOX_CONFIG_DIR"
  FNOX_CONFIG_DIR="$WORK/xdg" task --provider vault --allow-plain --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -ne 0 ]
  assert_output_has "XDG_CONFIG_HOME or FNOX_CONFIG_DIR"
  refute_file_has "$GLOBAL" GITHUB_APP
  refute_called "token generate"
}

@test "guide script: a project fnox.toml that defines the provider name itself is refused and left alone" {
  make_pem "$WORK/key.pem" one
  define_plain_provider vault
  printf '[providers]\nvault = { type = "plain" }\n\n[secrets]\n' > "$PROJ/fnox.toml"
  cp "$PROJ/fnox.toml" "$WORK/proj.copy"
  task --provider vault --allow-plain --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -ne 0 ]
  assert_output_has "defines 'vault' itself"
  cmp -s "$WORK/proj.copy" "$PROJ/fnox.toml"
  refute_file_has "$GLOBAL" GITHUB_APP
  refute_called "token generate"
}

@test "guide script: App values stored with age are not silently reused by another provider" {
  first_run
  [ "$status" -eq 0 ]
  { echo "[providers]"; grep "^age" "$GLOBAL"; echo 'vault = { type = "plain" }'; echo; sed -n "/^\[secrets\]/,\$p" "$GLOBAL"; } > "$WORK/global.new"
  mv "$WORK/global.new" "$GLOBAL"
  cp "$GLOBAL" "$WORK/global.copy"
  task --provider vault --allow-plain
  [ "$status" -ne 0 ]
  assert_output_has "stored with another provider"
  assert_output_has "--reset"
  cmp -s "$WORK/global.copy" "$GLOBAL"
}

@test "guide script: a stale age key file next to a run with another provider is left alone" {
  define_plain_provider vault
  mkdir -p "$(dirname "$AGE_KEY")"
  echo "stale" > "$AGE_KEY"
  make_pem "$WORK/key.pem" one
  task --provider vault --allow-plain --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -eq 0 ]
  [ "$(cat "$AGE_KEY")" = "stale" ]
}

@test "guide script: failure messages of another provider never mention age" {
  make_pem "$WORK/key.pem" one
  define_plain_provider vault
  STUB_FAIL=1 task --provider vault --allow-plain --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -ne 0 ]
  [[ "$output" != *age* ]]
  task --provider vault --app-id 111 --installation-id 222 --key-file "$WORK/key.pem"
  [ "$status" -ne 0 ]
  [[ "$output" != *" age"* ]]
}
