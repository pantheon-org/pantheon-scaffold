# Store a GitHub App token in fnox on a new machine

This page sets up one thing: a mise task, `gh-token:generate`, that creates a short-lived GitHub App installation token and keeps it encrypted in a project's `fnox.toml`, instead of in a plaintext `.env` file. The same page works on a first machine and on every later one.

Three terms, defined once:

- **GitHub App**: an app registered in GitHub that can act on repositories without a person's login. It has an **App id** and, once installed on an organisation or account, an **installation id**.
- **Private key**: a `.pem` file that proves requests come from the App. Anyone who holds it can act as the App, so it is stored encrypted and never printed.
- **fnox** (with **age**): fnox keeps secrets in a TOML file, encrypted with an age key. Only the age key file can decrypt them.

## Where to start

You need, before step 1:

1. A computer with [mise](https://mise.jdx.dev/) installed and working in your shell. Check with `mise --version`.
2. The App id, the installation id and a private key file for the App. All three come from the App's settings page in GitHub, which only the App's owner can open. If you cannot open it, ask the owner. If the key file is lost, ask the owner for a new one.
3. A project directory where the token should live. The task writes `fnox.toml` in the directory you run it from.

## Steps

1. Install the tools. Run:

   ```bash
   mise use -g fnox@latest age@latest
   gh extension install Link-/gh-token
   ```

   Check each one: `fnox --version`, `age --version` and `gh token --version` each print a version number. If `gh` is missing, install it with `mise use -g gh@latest`, then run the second command again.

2. Create the task file. The folder name and file name decide the task name, so use them exactly. Run `mkdir -p ~/.config/mise/tasks/gh-token`, then save the script below as `~/.config/mise/tasks/gh-token/generate`, then run `chmod +x ~/.config/mise/tasks/gh-token/generate`.

   ```bash
   #!/usr/bin/env bash
   #MISE description="Generate a GitHub App installation token and store it in ./fnox.toml (fnox, age)"
   #MISE alias="gh:gen"
   #
   # Stores the GitHub App values (id, installation id, private key) in the global
   # fnox config and the generated installation token in ./fnox.toml. Both are
   # encrypted with an age key. Nothing secret is printed or passed as an argument.
   #
   # First run asks for the App id, installation id and the path of the private
   # key file. Later runs ask for nothing.
   #
   # Usage: gh-token:generate [--reset] [--app-id ID] [--installation-id ID] [--key-file PATH]
   #   --reset   replace the stored App values (after the App key was rotated)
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
   app_id=""
   installation_id=""
   key_file=""
   while [ $# -gt 0 ]; do
   	case "$1" in
   	--reset) reset=1 ;;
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

   for tool in fnox age age-keygen gh; do
   	command -v "$tool" >/dev/null 2>&1 || die "'$tool' is not installed (mise install)"
   done
   gh token --version >/dev/null 2>&1 || die "the 'gh token' extension is not installed (gh extension install Link-/gh-token)"

   # The age key is created only on a machine that has no global fnox config yet.
   # A config with no key file means the key was lost: say so, create nothing.
   if [ ! -f "$AGE_KEY_FILE" ]; then
   	[ ! -f "$GLOBAL_CONFIG" ] || die "the age key file is missing but $GLOBAL_CONFIG exists; restore the key file from your backup, or move the config aside to start again"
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

   # Absent from the config is different from present but not decryptable.
   is_defined() {
   	grep -Eq "^${2}[[:space:]]*=" "$1"
   }

   store() {
   	# store <config> <name>: the value arrives on stdin
   	fnox set -c "$1" --provider "$PROVIDER" --no-daemon --non-interactive "$2" >/dev/null
   }

   read_secret() {
   	# read_secret <config> <name>
   	fnox get -c "$1" --no-daemon --non-interactive "$2"
   }

   need_first_run=0
   if [ "$reset" -eq 1 ]; then
   	need_first_run=1
   elif ! is_defined "$GLOBAL_CONFIG" "$APP_KEY_NAME" || ! is_defined "$GLOBAL_CONFIG" "$APP_ID_NAME" ||
   	! is_defined "$GLOBAL_CONFIG" "$INSTALLATION_ID_NAME"; then
   	need_first_run=1
   fi

   if [ "$need_first_run" -eq 1 ]; then
   	interactive=0
   	[ -t 0 ] && interactive=1
   	if [ -z "$app_id" ]; then
   		[ "$interactive" -eq 1 ] || die "no terminal: pass --app-id, --installation-id and --key-file"
   		read -r -p "GitHub App id: " app_id
   	fi
   	if [ -z "$installation_id" ]; then
   		[ "$interactive" -eq 1 ] || die "no terminal: pass --app-id, --installation-id and --key-file"
   		read -r -p "GitHub App installation id: " installation_id
   	fi
   	if [ -z "$key_file" ]; then
   		[ "$interactive" -eq 1 ] || die "no terminal: pass --app-id, --installation-id and --key-file"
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
   	say "stored the App values"
   fi

   app_id="$(read_secret "$GLOBAL_CONFIG" "$APP_ID_NAME")" || die "cannot decrypt the stored App id (wrong age key?)"
   installation_id="$(read_secret "$GLOBAL_CONFIG" "$INSTALLATION_ID_NAME")" || die "cannot decrypt the stored installation id (wrong age key?)"

   tmp_key="$(umask 077 && mktemp)"
   trap 'rm -f "$tmp_key"' EXIT
   read_secret "$GLOBAL_CONFIG" "$APP_KEY_NAME" >"$tmp_key" || die "cannot decrypt the stored private key (wrong age key?)"

   token="$(gh token generate --app-id "$app_id" --installation-id "$installation_id" --key "$tmp_key" --token-only)" ||
   	die "gh token generate failed; the stored token was left unchanged"
   case "$token" in '' | *[[:space:]]*) die "gh token generate returned an unusable value; the stored token was left unchanged" ;; esac
   [ "${#token}" -ge 20 ] || die "gh token generate returned an unusable value; the stored token was left unchanged"

   printf '%s' "$token" | store "$PROJECT_CONFIG" "$TOKEN_NAME"
   say "stored ${TOKEN_NAME} in ${PROJECT_CONFIG} (valid for about 1 hour; read it with: fnox exec -- <command>)"
   ```

   Check: `mise tasks ls` lists `gh-token:generate`. If it does not, the file name, the folder or the `chmod +x` is wrong.

3. Run the task from your project directory:

   ```bash
   cd path/to/your/project
   mise run gh-token:generate
   ```

   On the first run on a machine it asks three questions: the App id, the installation id and the path of the private key file. A path starting with `~` is accepted. You see:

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

5. Keep `fnox.toml` out of git. Add the line `fnox.toml` to the project's `.gitignore`. The value in the file is encrypted, but a token has no reason to be in a repository's history.

## Starting from the first machine's secrets

The steps above give a new machine its own age key, so nothing secret moves between machines: you supply the App values again from the App's settings page. This is the recommended route.

If you would rather reuse the first machine's stored values, copy both the age key file and the global fnox config from it to the same places on the new machine, using a channel you already trust for secrets, before step 3. Never send either through chat, email or a repository.

## Every day

- The token lives for about 1 hour. Run `mise run gh-token:generate` again when `gh` or an API call reports a bad credential. Each run replaces the token and changes nothing else.
- After the App's private key is rotated in GitHub, run `mise run gh-token:generate -- --reset` and give the new App values. Without `--reset` the stored key is never overwritten.

## When it fails

| The task says | Cause | Fix |
| --- | --- | --- |
| `'<tool>' is not installed` | A tool from step 1 is not on the `PATH` | Run step 1 again, then open a new shell |
| `the 'gh token' extension is not installed` | The `gh` extension is missing | `gh extension install Link-/gh-token` |
| `no terminal: pass --app-id, --installation-id and --key-file` | The task cannot ask questions here | Pass the three flags, as in step 3 |
| `the App id is a number` or `the installation id is a number` | A value with letters or spaces | Copy the number from the App's settings page |
| `cannot read a file at the path given` | The path is wrong or unreadable | Check the path with `ls -l <path>` |
| `the file is not a PEM private key` | The file does not start with `-----BEGIN` | Use the `.pem` file GitHub gave you for the App |
| `has no 'age' provider; add: ...` | A `fnox.toml` or global config already exists without the age provider | Add the line the message prints under `[providers]` |
| `the age key file is missing but ... exists` | The age key was deleted or never copied | Restore it from your backup, or move the global fnox config aside and start again with step 3 |
| `cannot decrypt the stored ...` | The age key file is not the one that encrypted the values | Restore the right key file, or run with `--reset` after moving the config aside |
| `gh token generate failed; the stored token was left unchanged` | GitHub refused: wrong ids, a key that does not belong to the App, an App not installed on the account, or no network | Check the three values on the App's settings page, then run with `--reset`. The previous token is still stored |
| `gh token generate returned an unusable value` | GitHub answered with something that is not a token | Run with `--reset`. If it repeats, check the App's status on GitHub |

## Where things end up and when they stop working

- The age key file and the global fnox config sit in the fnox folder under `~/.config`. The token sits in the project's `fnox.toml`.
- Losing the age key file makes the stored values unreadable. The App's private key is not lost: GitHub can issue a new one, and `--reset` stores it.
- Deleting a project's `fnox.toml` removes that project's token. Nothing else depends on it.
- Older setups that kept this token in a dotenvx `.env` leave `.env` and `.env.keys` files behind. Nothing reads them for this token any more. Delete them when you no longer need them.
