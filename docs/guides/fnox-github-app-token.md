# Store a GitHub App token in fnox on a new machine

This page sets up one thing: a mise task, `gh-token:generate`, that creates a short-lived GitHub App installation token and keeps it in a project's `fnox.toml`, held by an fnox provider, instead of in a plaintext `.env` file. The same page works on a first machine and on every later one.

Three terms, defined once:

- **GitHub App**: an app registered in GitHub that can act on repositories without a person's login. It has an **App id** and, once installed on an organisation or account, an **installation id**.
- **Private key**: a `.pem` file that proves requests come from the App. Anyone who holds it can act as the App, so it is never printed, and it must be held by a provider that encrypts.
- **fnox** and its **providers**: fnox keeps secrets in a TOML file, and each secret is held by a provider. fnox supports many providers (1Password, operating system keychains, cloud secret stores and others; see [the fnox documentation](https://fnox.jdx.dev/)). This script uses **age** by default: a provider that encrypts the values with a key file that only you hold. Another provider is chosen with `--provider`, as described in "Using another fnox provider" below.

## Where to start

You need, before step 1:

1. A computer with [mise](https://mise.jdx.dev/) installed and working in your shell. Check with `mise --version`.
2. The App id, the installation id and a private key file for the App. All three come from the App's settings page in GitHub, which only the App's owner can open. If you cannot open it, ask the owner. If the key file is lost, ask the owner for a new one.
3. A project directory where the token should live. The task writes `fnox.toml` in the directory you run it from.

If `~/.config/fnox/config.toml` already exists, or a `fnox.toml` already sits in the project, do not move or delete it: read "If this machine already has a fnox setup" below first. The age route refuses an existing config with no age key file rather than guessing at it.

## Steps

1. Install the tools. Run:

   ```bash
   mise use -g fnox@latest age@latest
   gh extension install Link-/gh-token
   ```

   Check each one: `fnox --version`, `age --version` and `gh token --version` each print a version number. If `gh` is missing, install it with `mise use -g gh@latest`, then run the second command again. `age` is needed only for the default age provider; leave it out if you use another provider. The task also installs the `fnox` and `age` versions named in its header through mise whenever it runs; the global install above is what makes `fnox exec` work in your own shell.

2. Create the task file. The folder name and file name decide the task name, so use them exactly. Run `mkdir -p ~/.config/mise/tasks/gh-token`, then save the script below as `~/.config/mise/tasks/gh-token/generate`, then run `chmod +x ~/.config/mise/tasks/gh-token/generate`.

   ```bash
   #!/usr/bin/env bash
   #MISE description="Generate a GitHub App installation token and store it in ./fnox.toml (fnox)"
   #MISE alias="gh:gen"
   #MISE tools={ fnox = "1.53.0", age = "1.3.2" }
   #
   # Stores the GitHub App values (id, installation id, private key) in the global
   # fnox config and the generated installation token in ./fnox.toml. Both are held
   # by the fnox provider named with --provider (age by default). Nothing secret is
   # printed or passed as an argument.
   #
   # First run asks for the App id, installation id and the path of the private
   # key file. Later runs ask for nothing.
   #
   # Usage: gh-token:generate [--provider NAME] [--allow-plain] [--reset]
   #                          [--app-id ID] [--installation-id ID] [--key-file PATH]
   #   --provider    the fnox provider that holds the values (default: age). Any
   #                 other name must already be defined in the global fnox config.
   #   --allow-plain allow a provider of type "plain", which stores clear text
   #   --reset       replace the stored App values (after the App key was rotated)
   #   the other flags give the first-run values without a terminal

   set -euo pipefail

   AGE_KEY_FILE="${HOME}/.config/fnox/age.txt"
   GLOBAL_CONFIG="${HOME}/.config/fnox/config.toml"
   # mise runs file tasks from $HOME and sets MISE_ORIGINAL_CWD to the caller's directory
   PROJECT_CONFIG="${MISE_ORIGINAL_CWD:-$PWD}/fnox.toml"
   PROVIDER="age"
   APP_ID_NAME="GITHUB_APP_ID"
   INSTALLATION_ID_NAME="GITHUB_APP_INSTALLATION_ID"
   APP_KEY_NAME="GITHUB_APP_PRIVATE_KEY"
   TOKEN_NAME="GH_TOKEN"

   die() {
   	printf 'gh-token:generate: %s\n' "$*" >&2
   	exit 1
   }

   say() {
   	printf 'gh-token:generate: %s\n' "$*" >&2
   }

   reset=0
   allow_plain=0
   app_id=""
   installation_id=""
   key_file=""
   while [ $# -gt 0 ]; do
   	case "$1" in
   	--reset) reset=1 ;;
   	--allow-plain) allow_plain=1 ;;
   	--provider)
   		[ $# -ge 2 ] || die "--provider needs a value"
   		PROVIDER="$2"
   		shift
   		;;
   	--app-id)
   		[ $# -ge 2 ] || die "--app-id needs a value"
   		app_id="$2"
   		shift
   		;;
   	--installation-id)
   		[ $# -ge 2 ] || die "--installation-id needs a value"
   		installation_id="$2"
   		shift
   		;;
   	--key-file)
   		[ $# -ge 2 ] || die "--key-file needs a value"
   		key_file="$2"
   		shift
   		;;
   	*) die "unknown argument: $1" ;;
   	esac
   	shift
   done

   case "$PROVIDER" in
   [A-Za-z0-9]*) ;;
   *) die "the provider name must start with a letter or digit" ;;
   esac
   case "$PROVIDER" in
   *[!A-Za-z0-9_-]*) die "the provider name may hold only letters, digits, '_' and '-'" ;;
   esac

   route=generic
   [ "$PROVIDER" != "age" ] || route=age

   have_tty=0
   [ -t 0 ] && have_tty=1

   # The age route holds everything with an age key and passes no prompts. Another
   # provider may need a sign-in, so prompts stay possible when a terminal is attached.
   fnox_flags=(--no-daemon)
   if [ "$route" = "age" ] || [ "$have_tty" -eq 0 ]; then
   	fnox_flags+=(--non-interactive)
   fi

   tools="fnox gh"
   [ "$route" != "age" ] || tools="fnox age age-keygen gh"
   for tool in $tools; do
   	command -v "$tool" >/dev/null 2>&1 || die "'$tool' is not installed (mise install)"
   done
   gh token --version >/dev/null 2>&1 || die "the 'gh token' extension is not installed (gh extension install Link-/gh-token)"

   if [ "$route" = "age" ]; then
   	# The age key is created only on a machine that has no global fnox config yet.
   	# If a config exists without the age key, it may use another provider: name it
   	# and the command that keeps it instead of reporting a lost age key.
   	if [ ! -f "$AGE_KEY_FILE" ]; then
   		[ ! -f "$GLOBAL_CONFIG" ] || {
   			others="$(fnox provider list -c "$GLOBAL_CONFIG" --no-daemon 2>/dev/null | grep -vx 'age' | tr '\n' ' ' | sed 's/ $//' || true)"
   			if [ -n "$others" ]; then
   				first="${others%% *}"
   				die "the age key file is missing, and $GLOBAL_CONFIG exists and defines the provider(s) '$others'; keep that setup and run with --provider $first (or restore the age key file from your backup)"
   			fi
   			die "the age key file is missing but $GLOBAL_CONFIG exists; restore the key file from your backup, or move the config aside to start again"
   		}
   		mkdir -p "$(dirname "$AGE_KEY_FILE")"
   		(umask 077 && age-keygen -o "$AGE_KEY_FILE" 2>/dev/null)
   		say "created a new age key file for fnox"
   	fi
   	recipient="$(age-keygen -y "$AGE_KEY_FILE")" || die "cannot read the age key file"

   	# A config file is created with the age provider when it does not exist. An
   	# existing file is never edited: it must already define the provider.
   	ensure_config() {
   		local file="$1"
   		if [ ! -f "$file" ]; then
   			mkdir -p "$(dirname "$file")"
   			(umask 077 && printf '[providers]\n%s = { type = "age", recipients = ["%s"], key_file = "%s" }\n\n[secrets]\n' \
   				"$PROVIDER" "$recipient" "$AGE_KEY_FILE" >"$file")
   			say "created $file"
   		elif ! grep -Eq "^${PROVIDER}[[:space:]]*=" "$file"; then
   			die "$file has no '${PROVIDER}' provider; add: ${PROVIDER} = { type = \"age\", recipients = [\"${recipient}\"], key_file = \"${AGE_KEY_FILE}\" }"
   		fi
   	}

   	ensure_config "$GLOBAL_CONFIG"
   	ensure_config "$PROJECT_CONFIG"
   else
   	# Another provider is defined by the user in the global fnox config, which
   	# this route never creates. The project file inherits it from there.
   	[ -z "${XDG_CONFIG_HOME:-}" ] && [ -z "${FNOX_CONFIG_DIR:-}" ] ||
   		die "XDG_CONFIG_HOME or FNOX_CONFIG_DIR is set; this task reads and writes the fnox config under ~/.config/fnox only. Unset it, or use the age route"
   	[ -f "$GLOBAL_CONFIG" ] ||
   		die "$GLOBAL_CONFIG not found; define the provider '$PROVIDER' there first (see the fnox documentation for providers). This route never creates that file"
   	providers="$(fnox provider list -c "$GLOBAL_CONFIG" --no-daemon 2>/dev/null || true)"
   	nl=$'\n'
   	case "${nl}${providers}${nl}" in
   	*"${nl}${PROVIDER}${nl}"*) ;;
   	*) die "$GLOBAL_CONFIG does not define a provider named '$PROVIDER'; define it there (the App values are stored in that file)" ;;
   	esac
   	if [ -f "$PROJECT_CONFIG" ]; then
   		grep -Eq "^[[:space:]]*\"?${PROVIDER}\"?[[:space:]]*=|^[[:space:]]*\[providers\.\"?${PROVIDER}\"?\]" "$PROJECT_CONFIG" &&
   			die "$PROJECT_CONFIG defines '$PROVIDER' itself; define the provider only in $GLOBAL_CONFIG"
   	fi
   	# Best effort: the script cannot tell whether a provider encrypts, but it can
   	# see a provider declared as type "plain", which stores clear text.
   	if awk -v n="$PROVIDER" '
   		/^[[:space:]]*\[/ { s = $0; gsub(/[[:space:]]/, "", s); insec = (s == "[providers." n "]" || s == "[providers.\"" n "\"]"); next }
   		insec && /^[[:space:]]*type[[:space:]]*=[[:space:]]*"plain"/ { found = 1 }
   		$0 ~ ("^[[:space:]]*\"?" n "\"?[[:space:]]*=") && /type[[:space:]]*=[[:space:]]*"plain"/ { found = 1 }
   		END { exit !found }' "$GLOBAL_CONFIG"; then
   		[ "$allow_plain" -eq 1 ] || die "the provider '$PROVIDER' is of type plain and would store the App private key and the token in clear text; pass --allow-plain only for a test"
   	fi
   	fnox provider test "$PROVIDER" -c "$GLOBAL_CONFIG" "${fnox_flags[@]}" >/dev/null 2>&1 ||
   		die "the provider '$PROVIDER' failed its connection test (run: fnox provider test $PROVIDER)"
   fi

   # Absent from the config is different from present but not readable.
   is_defined() {
   	grep -Eq "^${2}[[:space:]]*=" "$1"
   }

   # True when the stored entry was written with another provider.
   stored_elsewhere() {
   	local line
   	line="$(grep -E "^${2}[[:space:]]*=" "$1" || true)"
   	line="${line%%$'\n'*}"
   	[ -n "$line" ] && [[ ! $line =~ provider[[:space:]]*=[[:space:]]*\"${PROVIDER}\" ]]
   }

   store() {
   	# store <config> <name>: the value arrives on stdin
   	fnox set -c "$1" --provider "$PROVIDER" "${fnox_flags[@]}" "$2" >/dev/null ||
   		die "the provider '$PROVIDER' could not store a value (does it support storing?)"
   }

   read_secret() {
   	# read_secret <config> <name>
   	fnox get -c "$1" "${fnox_flags[@]}" "$2"
   }

   unreadable() {
   	# unreadable <what>
   	if [ "$route" = "age" ]; then
   		die "cannot decrypt the stored $1 (wrong age key?)"
   	fi
   	die "cannot read the stored $1 from the provider '$PROVIDER' (signed in? unlocked?)"
   }

   need_first_run=0
   if [ "$reset" -eq 1 ]; then
   	need_first_run=1
   elif ! is_defined "$GLOBAL_CONFIG" "$APP_KEY_NAME" || ! is_defined "$GLOBAL_CONFIG" "$APP_ID_NAME" ||
   	! is_defined "$GLOBAL_CONFIG" "$INSTALLATION_ID_NAME"; then
   	need_first_run=1
   else
   	for name in "$APP_ID_NAME" "$INSTALLATION_ID_NAME" "$APP_KEY_NAME"; do
   		! stored_elsewhere "$GLOBAL_CONFIG" "$name" ||
   			die "the App values were stored with another provider than '$PROVIDER'; run with --reset to store them with '$PROVIDER'"
   	done
   fi

   tmp_key="$(umask 077 && mktemp)"
   trap 'rm -f "$tmp_key"' EXIT

   if [ "$need_first_run" -eq 1 ]; then
   	if [ -z "$app_id" ]; then
   		[ "$have_tty" -eq 1 ] || die "no terminal: pass --app-id, --installation-id and --key-file"
   		read -r -p "GitHub App id: " app_id
   	fi
   	if [ -z "$installation_id" ]; then
   		[ "$have_tty" -eq 1 ] || die "no terminal: pass --app-id, --installation-id and --key-file"
   		read -r -p "GitHub App installation id: " installation_id
   	fi
   	if [ -z "$key_file" ]; then
   		[ "$have_tty" -eq 1 ] || die "no terminal: pass --app-id, --installation-id and --key-file"
   		read -r -p "Path of the GitHub App private key file (.pem): " key_file
   	fi
   	key_file="${key_file/#\~/$HOME}"
   	case "$app_id" in '' | *[!0-9]*) die "the App id is a number" ;; esac
   	case "$installation_id" in '' | *[!0-9]*) die "the installation id is a number" ;; esac
   	[ -f "$key_file" ] && [ -r "$key_file" ] || die "cannot read a file at the path given"
   	head -n 1 "$key_file" | grep -q -- '-----BEGIN .*PRIVATE KEY-----' || die "the file is not a PEM private key"

   	printf '%s' "$app_id" | store "$GLOBAL_CONFIG" "$APP_ID_NAME"
   	printf '%s' "$installation_id" | store "$GLOBAL_CONFIG" "$INSTALLATION_ID_NAME"
   	store "$GLOBAL_CONFIG" "$APP_KEY_NAME" <"$key_file"
   	read_secret "$GLOBAL_CONFIG" "$APP_KEY_NAME" >"$tmp_key" || unreadable "private key"
   	cmp -s "$tmp_key" "$key_file" || die "the private key read back from '$PROVIDER' differs from the file given; the provider changed it, so it cannot be used for this key"
   	say "stored the App values"
   fi

   app_id="$(read_secret "$GLOBAL_CONFIG" "$APP_ID_NAME")" || unreadable "App id"
   installation_id="$(read_secret "$GLOBAL_CONFIG" "$INSTALLATION_ID_NAME")" || unreadable "installation id"
   read_secret "$GLOBAL_CONFIG" "$APP_KEY_NAME" >"$tmp_key" || unreadable "private key"

   token="$(gh token generate --app-id "$app_id" --installation-id "$installation_id" --key "$tmp_key" --token-only)" ||
   	die "gh token generate failed; the stored token was left unchanged"
   case "$token" in '' | *[[:space:]]*) die "gh token generate returned an unusable value; the stored token was left unchanged" ;; esac
   [ "${#token}" -ge 20 ] || die "gh token generate returned an unusable value; the stored token was left unchanged"

   if [ "$route" != "age" ] && [ ! -f "$PROJECT_CONFIG" ]; then
   	(umask 077 && printf '[secrets]\n' >"$PROJECT_CONFIG")
   	say "created $PROJECT_CONFIG"
   fi
   printf '%s' "$token" | store "$PROJECT_CONFIG" "$TOKEN_NAME"
   say "stored ${TOKEN_NAME} in ${PROJECT_CONFIG} (valid for about 1 hour; read it with: fnox exec -- <command>)"
   ```

   Check: `mise tasks ls` lists `gh-token:generate`. If it does not, the file name, the folder or the `chmod +x` is wrong.

3. Run the task from your project directory:

   ```bash
   cd path/to/your/project
   mise run gh-token:generate
   ```

   On the first run on a machine, with the default age provider, it asks three questions: the App id, the installation id and the path of the private key file. A path starting with `~` is accepted. You see:

   ```text
   gh-token:generate: created a new age key file for fnox
   gh-token:generate: created <home>/.config/fnox/config.toml
   gh-token:generate: created <project>/fnox.toml
   gh-token:generate: stored the App values
   gh-token:generate: stored GH_TOKEN in <project>/fnox.toml (valid for about 1 hour; read it with: fnox exec -- <command>)
   ```

   The first line appears only on a machine that has no age key yet. Later runs ask nothing and print only the last line.

   Without a terminal (a script or another tool), pass the values instead: `mise run gh-token:generate -- --app-id <id> --installation-id <id> --key-file <path>`.

4. Check that the token is readable, without printing it. From the same project directory run:

   ```bash
   fnox exec -- sh -c 'echo "${#GH_TOKEN}"'
   ```

   It prints a number of 20 or more. A command that needs the token runs the same way: `fnox exec -- <command>`.

5. Keep `fnox.toml` out of git. Add the line `fnox.toml` to the project's `.gitignore`. With the age provider the value in the file is encrypted, but a token has no reason to be in a repository's history. With another provider, commit `fnox.toml` only if you know the provider stores ciphertext or a reference, not the value.

## Starting from the first machine's secrets (age provider)

The steps above give a new machine its own age key, so nothing secret moves between machines: you supply the App values again from the App's settings page. This is the recommended route.

If you would rather reuse the first machine's stored values, copy both the age key file and the global fnox config from it to the same places on the new machine, using a channel you already trust for secrets, before step 3. Never send either through chat, email or a repository.

## Using another fnox provider

fnox supports many providers besides age. The task can hold its values with any provider that can store values:

1. Define the provider in the global fnox config, `~/.config/fnox/config.toml`, following [the fnox documentation](https://fnox.jdx.dev/). On this route the task never creates or edits that file, and the App values are stored there. Do not define the same provider name in a project's `fnox.toml`: the task refuses that, because a project file can redirect where the token goes.
2. Run the task with the provider's name: `mise run gh-token:generate -- --provider <name>`. The first run asks for the same three values as step 3. Before it stores anything, the task checks that fnox lists the provider, that `fnox provider test <name>` passes, and that the provider is not of type `plain`.
3. Check the token as in step 4.

Things to know:

- **Clear text.** A provider of type `plain` stores the private key and the token as clear text. The task refuses it unless you add `--allow-plain`, which is for tests only. The task cannot check whether any other provider encrypts: that is yours to confirm. If the private key was ever stored in clear text in a folder that is synced, backed up or committed, delete that key in the App's settings, create a new one, run the task with `--reset` and a provider that encrypts, remove the old copies, and report it through your organisation's security process.
- **Storing.** The provider must support storing values. Some fnox providers are read-only, and the task stops with "could not store a value".
- **Sign-in.** A provider that asks you to sign in or unlock may ask on every call, because the task does not use fnox's background session. A first run makes about 7 calls. The task lets the provider ask only when a terminal is attached.
- **Names.** The task uses fixed entry names for the App id, the installation id, the private key and the token. In a remote store these become item names: check that none of them already holds something else. A store that keeps versions gets a new version of the token about every hour.
- **Switching.** Each stored entry remembers the provider that stored it, and the task refuses to use another provider for them until you run with `--reset`. Old copies stay where they were; delete them yourself.
- **Config location.** On this route the task stops when `XDG_CONFIG_HOME` or `FNOX_CONFIG_DIR` is set, because fnox would then read a different global file from the one the task writes.
- **Tests.** The tests of this script run the age provider and fnox's test-only `plain` provider. They do not exercise a real sign-in, a keychain or a cloud store.

## If this machine already has a fnox setup

An existing `~/.config/fnox/config.toml` usually has a provider such as `keychain` and possibly a profile with a `github-app` lease. Keep it: the age script is the fresh-machine path, and it never overwrites a provider another setup owns.

- A config with another provider and no age key file stops the default run with a message naming the provider (for example `the provider(s) 'keychain'`) and `--provider keychain`. Run the task with that flag (`mise run gh-token:generate -- --provider <name>`): it stores the App values through that provider and leaves its declaration untouched. A clear-text provider still needs `--allow-plain` (tests only).
- A profile with a native `github-app` lease needs no task and no `gh token` extension at all. fnox 1.51 can sign a JWT and mint the installation token itself:
  ```toml
  [providers.keychain]
  type = "keychain"
  service = "fnox"

  [profiles.pantheon-org.secrets]
  FNOX_GITHUB_APP_PRIVATE_KEY = { provider = "keychain", value = "github-app-private-key", env = false }

  [profiles.pantheon-org.leases.github]
  type = "github-app"
  app_id = "12345"
  installation_id = "67890"
  env_var = "GH_TOKEN"
  duration = "1h"

  [profiles.pantheon-org.leases.github.permissions]
  contents = "read"
  issues = "write"
  issue_types = "write"
  issue_fields = "read"
  pull_requests = "write"
  ```
  Then run any command through the lease: `fnox -P pantheon-org --no-daemon exec -- gh api ...`. The token is minted on demand and lasts about an hour. The `permissions` table only **narrows** the installation token; omitting it gives the token every permission the App was granted. A permission missing from the table makes the API answer `Resource not accessible by integration` even when the App has it: add the permission there (for example `issue_types = "write"` and `issue_fields = "read"` to manage issue types on the organisation, or `issue_fields = "read"` to read the issue fields), then run the command again. Check the App's installation permissions before blaming the App.

## Every day

- The token lives for about 1 hour. Run `mise run gh-token:generate` again when `gh` or an API call reports a bad credential. Each run replaces the token and changes nothing else.
- After the App's private key is rotated in GitHub, run `mise run gh-token:generate -- --reset` and give the new App values. Without `--reset` the stored key is never overwritten.

## When it fails

| The task says | Cause | Fix |
| --- | --- | --- |
| `'<tool>' is not installed` | A tool from step 1 is not on the `PATH` (`age` and `age-keygen` are needed only for the age provider) | Run step 1 again, then open a new shell |
| `the 'gh token' extension is not installed` | The `gh` extension is missing | `gh extension install Link-/gh-token` |
| `no terminal: pass --app-id, --installation-id and --key-file` | The task cannot ask questions here | Pass the three flags, as in step 3 |
| `the App id is a number` or `the installation id is a number` | A value with letters or spaces | Copy the number from the App's settings page |
| `cannot read a file at the path given` | The path is wrong or unreadable | Check the path with `ls -l <path>` |
| `the file is not a PEM private key` | The file does not start with `-----BEGIN` | Use the `.pem` file GitHub gave you for the App |
| `has no 'age' provider; add: ...` | A `fnox.toml` or global config already exists without the age provider | Add the line the message prints under `[providers]` |
| `the provider name must start with a letter or digit` or `may hold only letters, digits, '_' and '-'` | A `--provider` value that is not a plain name | Use the name as it appears in the fnox config |
| `XDG_CONFIG_HOME or FNOX_CONFIG_DIR is set` | fnox would read a global file the task does not write | Unset the variable for this run, or use the age provider |
| `<file> not found; define the provider '<name>' there first` | The global fnox config does not exist | Create it and define the provider (see "Using another fnox provider") |
| `does not define a provider named '<name>'` | The provider is not in the global fnox config | Define it there; `fnox provider list` shows what fnox sees |
| `<file> defines '<name>' itself` | A project `fnox.toml` defines the provider | Remove it from the project file and define it in the global config only |
| `the provider '<name>' is of type plain` | The provider stores clear text | Use a provider that encrypts. `--allow-plain` is for tests only |
| `the provider '<name>' failed its connection test` | The provider is not reachable, signed in or unlocked | Run `fnox provider test <name>`, fix what it reports, run the task again |
| `the provider '<name>' could not store a value` | The provider cannot store values, or refused this one | Choose a provider that supports storing |
| `the App values were stored with another provider than '<name>'` | The entries remember the provider that stored them | Run with `--reset` and `--provider <name>`, then delete the old copies |
| `cannot read the stored ... from the provider` | The provider is not signed in or unlocked | Sign in or unlock it, then run the task again |
| `the private key read back from '<name>' differs from the file given` | The provider changed the key while storing it | Choose another provider |
| `the age key file is missing, and ... defines the provider(s) ...` | The global fnox config belongs to another setup (for example `keychain`), not to an age setup whose key was lost | Keep that setup and run with the named provider: `--provider <name>` |
| `the age key file is missing but ... exists` | The age key was deleted or never copied, and the config defines only age | Restore it from your backup, or move the global fnox config aside and start again with step 3 |
| `Resource not accessible by integration` from an API call with a lease token | The lease `permissions` table narrows the token and lacks a permission, or the App installation was not granted it | Add the missing permission to the lease `permissions` table (for example `issue_types = "write"` and `issue_fields = "read"`), or remove the table to use all installation grants; check the App's installation permissions first |
| `Failed to parse age identity: identity file contains non-identity data`, then `cannot decrypt the stored ...` | The age key file holds a post-quantum key (`AGE-SECRET-KEY-PQ-1...`, which `age-keygen` writes from age 1.4.0) and the fnox that ran is too old to read it: fnox 1.33.0 cannot, 1.53.0 can | Run the task with `mise run gh-token:generate`, which uses the fnox its header pins, and upgrade the fnox you use for `fnox exec` to the same version |
| `cannot decrypt the stored ...` | The age key file is not the one that encrypted the values | Restore the right key file, or run with `--reset` after moving the config aside |
| `gh token generate failed; the stored token was left unchanged` | GitHub refused: wrong ids, a key that does not belong to the App, an App not installed on the account, or no network | Check the three values on the App's settings page, then run with `--reset`. The previous token is still stored |
| `gh token generate returned an unusable value` | GitHub answered with something that is not a token | Run with `--reset`. If it repeats, check the App's status on GitHub |

## Where things end up and when they stop working

- The App values sit in the global fnox config, and the token sits in the project's `fnox.toml`. With the age provider, the age key file sits next to the global config in the fnox folder under `~/.config`.
- An existing setup with another provider or a native `github-app` lease is kept: pass `--provider <name>` to the task or run commands through the lease with `fnox -P <profile> exec -- <command>`. Its provider declarations and lease `permissions` table stay yours; the task never edits them.
- A project directory whose parent folders hold a `fnox.toml` that redefines the provider name makes `fnox exec` print an empty `GH_TOKEN` without an error. If the token is empty and the task succeeded, look in the parent folders.
- Losing the age key file makes the stored values unreadable. The App's private key is not lost: GitHub can issue a new one, and `--reset` stores it.
- Deleting a project's `fnox.toml` removes that project's token. Nothing else depends on it.
- Older setups that kept this token in a dotenvx `.env` leave `.env` and `.env.keys` files behind. Nothing reads them for this token any more. Delete them when you no longer need them.
