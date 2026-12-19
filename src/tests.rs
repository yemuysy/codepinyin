use super::*;
use tempfile::TempDir;
struct Fixture {
    _root: TempDir,
    user: PathBuf,
    shared: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        // macOS can set TMPDIR under the /var symlink. Normalize only this
        // test-owned root. User-supplied CLI paths keep all link checks.
        #[cfg(unix)]
        let base = fs::canonicalize(root.path()).unwrap();
        #[cfg(not(unix))]
        let base = root.path();
        let user = base.join("词库 空间");
        let shared = base.join("Weasel data");
        fs::create_dir(&user).unwrap();
        fs::create_dir_all(shared.join("opencc")).unwrap();
        for (name, data) in [
            (
                "default.yaml",
                include_str!("../tests/fixtures/sample-default.txt"),
            ),
            (
                "luna_pinyin.dict.yaml",
                include_str!("../tests/fixtures/sample-dict.txt"),
            ),
            (
                "opencc/t2s.json",
                include_str!("../tests/fixtures/local-t2s.json"),
            ),
            (
                "opencc/chars.txt",
                include_str!("../tests/fixtures/chars.txt"),
            ),
        ] {
            fs::write(shared.join(name), data).unwrap();
        }
        Self {
            _root: root,
            user,
            shared,
        }
    }
    fn install(&self) -> Result<&'static str> {
        apply(&self.user, &self.shared, true)
    }
}

#[test]
fn inspect_install_repeat_and_rollback_preserve_unrelated_data() {
    let f = Fixture::new();
    let unrelated = [
        "default.custom.yaml",
        "luna_pinyin.userdb",
        "weasel.custom.yaml",
        "user.yaml",
    ];
    for name in unrelated {
        fs::write(f.user.join(name), b"unchanged").unwrap();
    }
    assert_eq!(apply(&f.user, &f.shared, false), Ok(msg::READY));
    assert_eq!(fs::read_dir(&f.user).unwrap().count(), 4);
    assert_eq!(f.install(), Ok(msg::DONE));
    assert_eq!(f.install(), Ok(msg::MATCH));
    let backup = rollback(&f.user).unwrap();
    assert_eq!(fs::read(backup).unwrap(), INSTALLED);
    assert!(!f.user.join(PROFILE).exists());
    assert_eq!(rollback(&f.user), Err(msg::MISSING));
    for name in unrelated {
        assert_eq!(fs::read(f.user.join(name)).unwrap(), b"unchanged");
    }
}
#[test]
fn missing_files_and_invalid_opencc_stop_before_write() {
    let f = Fixture::new();
    let path = f.shared.join("opencc/t2s.json");
    for content in [
        r#"{"conversion_chain":[]}"#,
        r#"{"conversion_chain":[{"dict":{"file":"../default.yaml"}}]}"#,
        "{",
    ] {
        fs::write(&path, content).unwrap();
        assert_eq!(f.install(), Err(msg::OPENCC));
    }
    fs::write(&path, include_str!("../tests/fixtures/local-t2s.json")).unwrap();
    fs::remove_file(f.shared.join("opencc/chars.txt")).unwrap();
    assert_eq!(f.install(), Err(msg::OPENCC));
    fs::remove_file(f.shared.join("luna_pinyin.dict.yaml")).unwrap();
    assert_eq!(f.install(), Err(msg::BASE));
    assert_eq!(fs::read_dir(&f.user).unwrap().count(), 0);
}
#[test]
fn existing_profiles_and_overrides_never_overwritten() {
    for name in [
        PROFILE,
        "codepinyin.custom.yaml",
        "luna_pinyin.dict.yaml",
        "opencc/t2s.json",
    ] {
        let f = Fixture::new();
        fs::create_dir(f.user.join("opencc")).unwrap();
        let original = f.user.join(name);
        fs::write(&original, "test").unwrap();
        assert_eq!(f.install(), Err(msg::CUSTOM));
        assert_eq!(fs::read(original).unwrap(), b"test");
    }
}
#[test]
fn edited_or_manually_placed_profile_cannot_be_rolled_back() {
    let f = Fixture::new();
    assert_eq!(f.install(), Ok(msg::DONE));
    let destination = f.user.join(PROFILE);
    for text in ["changed", include_str!("../codepinyin.schema.yaml")] {
        fs::write(&destination, text).unwrap();
        assert_eq!(rollback(&f.user), Err(msg::MISSING));
        assert_eq!(fs::read_to_string(&destination).unwrap(), text);
    }
}
#[test]
fn require_explicit_disjoint_paths() {
    let f = Fixture::new();
    assert_eq!(run(&["install".into()]), Err(msg::HELP));
    assert_eq!(apply(&f.user, &f.user, true), Err(msg::USER));
    assert_eq!(
        apply(&f.shared.join("opencc"), &f.shared, true),
        Err(msg::USER)
    );
    assert_eq!(apply(Path::new("."), &f.shared, true), Err(msg::PATH));
    assert_eq!(apply(&f.user.join(".."), &f.shared, true), Err(msg::PATH));
    assert_eq!(fs::read_dir(&f.user).unwrap().count(), 0);
}
#[cfg(unix)]
#[test]
fn refuse_symbolic_links() {
    use std::os::unix::fs::symlink;
    let f = Fixture::new();
    let link = f.user.join("link");
    symlink(&f.shared, &link).unwrap();
    assert_eq!(directory(&link), Err(msg::PATH));
    symlink(f.shared.join("default.yaml"), f.user.join(PROFILE)).unwrap();
    assert_eq!(f.install(), Err(msg::CUSTOM));
    assert_eq!(rollback(&f.user), Err(msg::MISSING));
}
#[test]
fn bilingual_help_and_messages() {
    for text in [
        msg::HELP,
        msg::HEADER,
        msg::ESSAY,
        msg::VERSION,
        msg::WINDOWS,
        msg::MACOS,
        msg::LINUX,
        msg::OTHER,
        msg::OK,
        msg::REVIEW,
        msg::SHARED_OK,
        msg::PATH,
        msg::USER,
        msg::IO,
        msg::BASE,
        msg::OPENCC,
        msg::CUSTOM,
        msg::MATCH,
        msg::READY,
        msg::DONE,
        msg::MISSING,
        msg::RESTORED,
    ] {
        assert!(text.chars().any(|c| ('一'..='龥').contains(&c)));
        assert!(text.chars().any(|c| c.is_ascii_alphabetic()));
    }
}

#[test]
fn guide_and_shared_probe_are_read_only() {
    let f = Fixture::new();
    for command in ["--version", "guide", "--help"] {
        assert_eq!(run(&[command.into()]), Ok(()));
    }
    let probe = [
        OsString::from("check"),
        "--shared".into(),
        f.shared.clone().into_os_string(),
    ];
    assert_eq!(run(&probe), Ok(()));
    assert_eq!(
        run(&["install".into(), probe[1].clone(), probe[2].clone()]),
        Err(msg::HELP)
    );
    fs::remove_file(f.shared.join("default.yaml")).unwrap();
    assert_eq!(run(&probe), Err(msg::BASE));
    assert_eq!(fs::read_dir(&f.user).unwrap().count(), 0);
    assert!(!f.shared.join(PROFILE).exists());
}
#[test]
fn converter_requires_a_dictionary_in_every_step() {
    let f = Fixture::new();
    let config = f.shared.join("opencc/t2s.json");
    for bad in [
        r#"{"conversion_chain":[{"dict":{"file":"chars.txt"}},{}]}"#,
        r#"{"conversion_chain":[{"file":"chars.txt"}]}"#,
        r#"{"conversion_chain":[{"dict":{"file":"chars.txt"}}],"segmentation":{"dict":{"file":"../outside"}}}"#,
    ] {
        fs::write(&config, bad).unwrap();
        assert_eq!(f.install(), Err(msg::OPENCC));
        assert!(!f.user.join(PROFILE).exists());
    }
}
#[test]
fn portable_cli_recognizes_unmodified_010_profiles() {
    let f = Fixture::new();
    assert!(msg::VERSION.contains("Schema 0.1.0"));
    assert!(include_str!("../codepinyin.schema.yaml").contains("version: \"0.1.0\""));
    fs::write(f.user.join(PROFILE), INSTALLED).unwrap();
    assert_eq!(apply(&f.user, &f.shared, false), Ok(msg::MATCH));
    assert_eq!(f.install(), Ok(msg::MATCH));
    assert_eq!(fs::read(rollback(&f.user).unwrap()).unwrap(), INSTALLED);
}
#[cfg(unix)]
#[test]
fn symlink_ancestor_never_bypasses_checks() {
    let f = Fixture::new();
    let alias = f.user.join("alias");
    std::os::unix::fs::symlink(&f.shared, &alias).unwrap();
    assert_eq!(directory(&alias.join("opencc")), Err(msg::PATH));
    assert_eq!(
        apply(&alias.join("opencc"), &f.shared, true),
        Err(msg::PATH)
    );
    assert_eq!(directory(Path::new("/")), Err(msg::PATH));
}

fn synthetic_luna(f: &Fixture, options: &str) {
    let header=format!("\u{feff}# example\r\n---\r\nname: \"luna_pinyin\"\r\nversion: 1\r\n{options}\r\n...\r\n你\tni\t1\r\n");
    fs::write(f.shared.join("luna_pinyin.dict.yaml"), header).unwrap();
}
#[test]
fn preset_requires_essay_only_when_enabled() {
    for options in [
        "",
        "# use_preset_vocabulary: true",
        "use_preset_vocabulary: false",
    ] {
        let f = Fixture::new();
        synthetic_luna(&f, options);
        assert_eq!(f.install(), Ok(msg::DONE));
    }
    let f = Fixture::new();
    synthetic_luna(&f, "use_preset_vocabulary: true # standard Luna");
    let path = f.shared.join("essay.txt");
    assert_eq!(apply(&f.user, &f.shared, false), Err(msg::ESSAY));
    assert_eq!(f.install(), Err(msg::ESSAY));
    for text in ["", "# only comments", "bad format", "你好\twrong"] {
        fs::write(&path, text).unwrap();
        assert_eq!(f.install(), Err(msg::ESSAY));
    }
    assert_eq!(fs::read_dir(&f.user).unwrap().count(), 0);
    fs::write(&path, "\u{feff}# synthetic\r\n你好\t32\r\n").unwrap();
    assert_eq!(apply(&f.user, &f.shared, false), Ok(msg::READY));
    assert_eq!(f.install(), Ok(msg::DONE));
}
#[test]
fn malformed_or_ambiguous_headers_and_local_essay_stop_before_install() {
    let f = Fixture::new();
    for opts in [
        "use_preset_vocabulary: maybe",
        "use_preset_vocabulary: false\nuse_preset_vocabulary: true",
        "import_tables: [unknown]",
    ] {
        synthetic_luna(&f, opts);
        assert_eq!(f.install(), Err(msg::HEADER));
    }
    synthetic_luna(&f, "use_preset_vocabulary: true");
    fs::write(f.shared.join("essay.txt"), "你好\t32\n").unwrap();
    fs::write(f.user.join("essay.txt"), "keep").unwrap();
    assert_eq!(f.install(), Err(msg::CUSTOM));
    assert_eq!(fs::read(f.user.join("essay.txt")).unwrap(), b"keep");
    assert!(!f.user.join(PROFILE).exists());
}
