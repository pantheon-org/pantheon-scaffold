//! Property-based tests. Each property states a law that must hold for every input the generator can make; quickcheck
//! runs it on 100 generated inputs per run and shrinks a failing input to a small one before it reports it.
//!
//! The example tests in each module pin chosen cases, and `hostile_inputs.rs` pins the shapes that have broken parsers
//! elsewhere. These properties cover the space between: the order laws of `semver`, the round trips of `checksums`,
//! `freshness` and `manifest`, and the invariants of `pinmask`, `equality` and `paths`.
//!
//! A law such as antisymmetry also holds for an order that is consistent but wrong (pre-release numbers compared as
//! text), so each module has at least one property tied to what the function means: a model check, a round trip, or a
//! bound such as "never outside the root".
//!
//! `QUICKCHECK_TESTS` and `QUICKCHECK_GENERATOR_SIZE` raise the case count and the input size for a local soak run; CI
//! keeps the defaults. ADR-0031 records why quickcheck was chosen.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use quickcheck::{Arbitrary, Gen, TestResult, quickcheck};
use scaffold_core::checksums::{Checksum, format_checksums, parse_checksums};
use scaffold_core::contract::FileClass;
use scaffold_core::equality::{compare_workflows, find_duplicate_keys};
use scaffold_core::freshness::{parse_freshness, render_freshness};
use scaffold_core::manifest::{Manifest, ManifestEntry, parse_manifest, serialise_manifest};
use scaffold_core::paths::resolve_inside;
use scaffold_core::pinmask::mask_pinned_uses;
use scaffold_core::semver::{compare_semver, parse_semver};

// ---- generators -------------------------------------------------------------------------------------------------

fn pick<'a>(g: &mut Gen, items: &'a [&'a str]) -> &'a str {
    g.choose(items).expect("the list is not empty")
}

/// A version string `parse_semver` must accept: `[v]X.Y.Z[-pre]`.
#[derive(Clone, Debug)]
struct Version(String);

impl Arbitrary for Version {
    fn arbitrary(g: &mut Gen) -> Self {
        let n = |g: &mut Gen| u64::arbitrary(g) % 20;
        let mut s = format!("{}{}.{}.{}", pick(g, &["", "v"]), n(g), n(g), n(g));
        if bool::arbitrary(g) {
            let parts = 1 + usize::arbitrary(g) % 3;
            let ids: Vec<&str> = (0..parts)
                .map(|_| pick(g, &["rc", "alpha", "beta", "0", "1", "2", "10", "x-y"]))
                .collect();
            s = format!("{s}-{}", ids.join("."));
        }
        Version(s)
    }
}

/// A checksum line `format_checksums` accepts: 64 lowercase hex characters and a name with no whitespace.
#[derive(Clone, Debug)]
struct Sum(Checksum);

fn is_valid_name(name: &str) -> bool {
    !name.is_empty() && !name.chars().any(char::is_whitespace)
}

impl Arbitrary for Sum {
    fn arbitrary(g: &mut Gen) -> Self {
        let hex = "0123456789abcdef".as_bytes();
        let sha256 = (0..64)
            .map(|_| char::from(*g.choose(hex).expect("hex digits")))
            .collect();
        let name: String = String::arbitrary(g)
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let name = if name.is_empty() {
            "a".to_owned()
        } else {
            name
        };
        Sum(Checksum { sha256, name })
    }

    fn shrink(&self) -> Box<dyn Iterator<Item = Self>> {
        let sha256 = self.0.sha256.clone();
        Box::new(
            self.0
                .name
                .shrink()
                .filter(|name| is_valid_name(name))
                .map(move |name| {
                    Sum(Checksum {
                        sha256: sha256.clone(),
                        name,
                    })
                }),
        )
    }
}

/// Any manifest the runner could hold: every field set or not, any text in the paths, versions and hashes.
#[derive(Clone, Debug)]
struct AnyManifest(Manifest);

fn arbitrary_entry(g: &mut Gen) -> ManifestEntry {
    ManifestEntry {
        class: *g
            .choose(&[FileClass::Owned, FileClass::Seed, FileClass::External])
            .expect("three classes"),
        hash: Option::<String>::arbitrary(g),
        remove_on_detach: bool::arbitrary(g),
        builtins: Vec::new(),
    }
}

impl Arbitrary for AnyManifest {
    fn arbitrary(g: &mut Gen) -> Self {
        let files = (0..usize::arbitrary(g) % 8)
            .map(|_| (String::arbitrary(g), arbitrary_entry(g)))
            .collect();
        AnyManifest(Manifest {
            package_version: Option::<String>::arbitrary(g),
            files,
            presets: BTreeMap::<String, String>::arbitrary(g),
        })
    }
}

/// A block-style YAML document built from a tree, so the test knows what it holds: whether two keys of one mapping are
/// the same. Keys come from a small set, so duplicates are common.
#[derive(Clone, Debug)]
enum Node {
    Scalar(&'static str),
    List(Vec<&'static str>),
    Map(Vec<(&'static str, Node)>),
}

const KEYS: &[&str] = &["a", "b", "on", "run", "with"];
const SCALARS: &[&str] = &["1", "x", "true", "null", "'quoted: text'", "a b", "\"v1\""];

impl Node {
    fn arbitrary_at(g: &mut Gen, depth: usize) -> Self {
        let scalar = |g: &mut Gen| *g.choose(SCALARS).expect("scalars");
        match u8::arbitrary(g) % if depth == 0 { 2 } else { 3 } {
            0 => Node::Scalar(scalar(g)),
            1 => Node::List(
                (0..1 + usize::arbitrary(g) % 3)
                    .map(|_| scalar(g))
                    .collect(),
            ),
            _ => Node::Map(
                (0..1 + usize::arbitrary(g) % 4)
                    .map(|_| {
                        let key = *g.choose(KEYS).expect("keys");
                        (key, Node::arbitrary_at(g, depth - 1))
                    })
                    .collect(),
            ),
        }
    }

    /// Whether any mapping in the tree names one key twice.
    fn has_duplicate_key(&self) -> bool {
        match self {
            Node::Map(pairs) => {
                let mut seen = std::collections::HashSet::new();
                pairs.iter().any(|(key, _)| !seen.insert(*key))
                    || pairs.iter().any(|(_, value)| value.has_duplicate_key())
            }
            _ => false,
        }
    }

    fn write(&self, indent: usize, out: &mut String) {
        let pad = " ".repeat(indent);
        match self {
            Node::Map(pairs) => {
                for (key, value) in pairs {
                    match value {
                        Node::Scalar(s) => out.push_str(&format!("{pad}{key}: {s}\n")),
                        _ => {
                            out.push_str(&format!("{pad}{key}:\n"));
                            value.write(indent + 2, out);
                        }
                    }
                }
            }
            Node::List(items) => {
                for item in items {
                    out.push_str(&format!("{pad}- {item}\n"));
                }
            }
            Node::Scalar(s) => out.push_str(&format!("{pad}{s}\n")),
        }
    }
}

#[derive(Clone, Debug)]
struct Yaml {
    tree: Node,
    text: String,
}

impl Arbitrary for Yaml {
    fn arbitrary(g: &mut Gen) -> Self {
        let tree = Node::Map(
            (0..1 + usize::arbitrary(g) % 4)
                .map(|_| (*g.choose(KEYS).expect("keys"), Node::arbitrary_at(g, 3)))
                .collect(),
        );
        let mut text = String::new();
        tree.write(0, &mut text);
        Yaml { tree, text }
    }
}

/// A relative path made of the parts that matter to `resolve_inside`: names, `.` and `..`, empty parts, a symlink that
/// points outside the root, and the characters it refuses (a leading `/` or `~`, a backslash, a NUL).
#[derive(Clone, Debug)]
struct RelPath(String);

impl Arbitrary for RelPath {
    fn arbitrary(g: &mut Gen) -> Self {
        let parts: Vec<&str> = (0..1 + usize::arbitrary(g) % 6)
            .map(|_| {
                pick(
                    g,
                    &[
                        "a", "inside", "out", "inner", "..", ".", "", "~", "a\\b", "x\0", "new",
                    ],
                )
            })
            .collect();
        RelPath(parts.join("/"))
    }

    fn shrink(&self) -> Box<dyn Iterator<Item = Self>> {
        let parts: Vec<String> = self.0.split('/').map(str::to_owned).collect();
        let count = if parts.len() > 1 { parts.len() } else { 0 };
        Box::new((0..count).map(move |skip| {
            let kept: Vec<&str> = parts
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, p)| p.as_str())
                .collect();
            RelPath(kept.join("/"))
        }))
    }
}

/// A repository root holding a directory, a symlink to that directory, and a symlink `out` to a directory outside it.
struct Fixture {
    _root: tempfile::TempDir,
    _outside: tempfile::TempDir,
    root: PathBuf,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().expect("a temporary root");
    let outside = tempfile::tempdir().expect("a temporary outside directory");
    std::fs::create_dir(root.path().join("inside")).expect("a directory in the root");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside.path(), root.path().join("out")).expect("a link out");
        std::os::unix::fs::symlink(root.path().join("inside"), root.path().join("inner"))
            .expect("a link in");
    }
    let real = root.path().canonicalize().expect("the root resolves");
    Fixture {
        _root: root,
        _outside: outside,
        root: real,
    }
}

/// The deepest existing ancestor of `path`, followed through every symlink.
fn real_ancestor(path: &Path) -> PathBuf {
    let mut probe = path.to_owned();
    loop {
        if let Ok(real) = probe.canonicalize() {
            return real;
        }
        match probe.parent() {
            Some(parent) => probe = parent.to_owned(),
            None => return probe,
        }
    }
}

// ---- properties -------------------------------------------------------------------------------------------------

quickcheck! {
    /// Semver precedence is a total order: reflexive, antisymmetric and transitive.
    fn semver_compare_is_reflexive(v: Version) -> bool {
        compare_semver(&v.0, &v.0) == Ok(Ordering::Equal)
    }

    fn semver_compare_is_antisymmetric(a: Version, b: Version) -> bool {
        compare_semver(&a.0, &b.0).map(Ordering::reverse) == compare_semver(&b.0, &a.0)
    }

    fn semver_compare_is_transitive(a: Version, b: Version, c: Version) -> TestResult {
        let (Ok(ab), Ok(bc)) = (compare_semver(&a.0, &b.0), compare_semver(&b.0, &c.0)) else {
            return TestResult::failed();
        };
        if ab != bc || ab == Ordering::Equal {
            return TestResult::discard();
        }
        TestResult::from_bool(compare_semver(&a.0, &c.0) == Ok(ab))
    }

    /// The model check: numeric pre-release identifiers compare as numbers, not as text.
    fn semver_numeric_pre_releases_compare_as_numbers(m: u64, n: u64) -> bool {
        compare_semver(&format!("1.0.0-{m}"), &format!("1.0.0-{n}")) == Ok(m.cmp(&n))
    }

    /// A release sorts after every pre-release of the same version.
    fn semver_release_follows_its_pre_releases(v: Version) -> TestResult {
        let Some((release, _)) = v.0.split_once('-') else { return TestResult::discard() };
        TestResult::from_bool(compare_semver(release, &v.0) == Ok(Ordering::Greater))
    }

    /// Any text either parses or is refused; nothing panics.
    fn semver_parse_never_panics(text: String) -> bool {
        let _ = parse_semver(&text);
        true
    }

    /// `parse_checksums` is the inverse of `format_checksums`, up to the order of the lines.
    fn checksums_round_trip(list: Vec<Sum>) -> bool {
        let list: Vec<Checksum> = list.into_iter().map(|s| s.0).collect();
        let Ok(text) = format_checksums(&list) else { return false };
        let Ok(mut back) = parse_checksums(&text) else { return false };
        let mut want = list;
        let key = |c: &Checksum| (c.name.clone(), c.sha256.clone());
        back.sort_by_key(key);
        want.sort_by_key(key);
        back == want
    }

    /// Masking is idempotent on any text, and leaves text with no `uses:` alone.
    fn pinmask_is_idempotent(text: String) -> bool {
        let once = mask_pinned_uses(&text);
        mask_pinned_uses(&once) == once
    }

    fn pinmask_leaves_text_without_uses_alone(text: String) -> TestResult {
        if text.contains("uses:") {
            return TestResult::discard();
        }
        TestResult::from_bool(mask_pinned_uses(&text) == text)
    }

    /// The freshness record reads back as the second it was written for.
    fn freshness_round_trips(secs: u32) -> bool {
        let Ok(t) = time::OffsetDateTime::from_unix_timestamp(i64::from(secs)) else { return false };
        parse_freshness(&render_freshness(t)).ok() == Some(t)
    }

    /// `parse_manifest` is the inverse of `serialise_manifest`, and the text is a fixed point.
    fn manifest_round_trips(m: AnyManifest) -> bool {
        let text = serialise_manifest(&m.0);
        parse_manifest(&text).is_ok_and(|back| back == m.0 && serialise_manifest(&back) == text)
    }

    /// A workflow equals itself: no difference, and it is called equal exactly when it has no duplicate key.
    fn equality_a_workflow_equals_itself(y: Yaml) -> bool {
        compare_workflows(&y.text, &y.text).is_ok_and(|c| {
            c.differences.is_empty() && c.equal == c.duplicate_keys.is_empty()
        })
    }

    /// The model check: a duplicate key is reported exactly when the generated tree has one.
    fn equality_finds_exactly_the_duplicate_keys(y: Yaml) -> bool {
        find_duplicate_keys(&y.text).is_empty() != y.tree.has_duplicate_key()
    }

    /// On any text, the comparison returns and duplicate detection does not panic.
    fn equality_never_panics(a: String, b: String) -> bool {
        let _ = compare_workflows(&a, &b);
        let _ = find_duplicate_keys(&a);
        true
    }

    /// Whatever the path, an accepted one lies inside the root, through every symlink.
    fn paths_never_resolve_outside_the_root(rel: RelPath) -> bool {
        let f = fixture();
        match resolve_inside(&f.root, &rel.0) {
            Ok(abs) => abs.starts_with(&f.root) && real_ancestor(&abs).starts_with(&f.root),
            Err(_) => true,
        }
    }

    /// The same bound on any text, not only the parts the generator above knows matter.
    fn paths_never_resolve_outside_the_root_for_any_text(rel: String) -> bool {
        let f = fixture();
        match resolve_inside(&f.root, &rel) {
            Ok(abs) => abs.starts_with(&f.root) && real_ancestor(&abs).starts_with(&f.root),
            Err(_) => true,
        }
    }
}
