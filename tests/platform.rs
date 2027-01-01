use std::fs;
use unleech::{
    doctor::{CommandRunner, doctor},
    platform::Platform,
    *,
};
#[test]
fn mac_layout() {
    assert_test_sandbox();
    let dir = tempfile::tempdir().unwrap();
    let ctx = Context {
        home: dir.path().to_owned(),
        platform: Platform::Macos,
    };
    let brew = ctx.home.join("Library/Caches/Homebrew/downloads");
    fs::create_dir_all(&brew).unwrap();
    for name in [
        format!("{}--wget.bottle.tar.gz", "a".repeat(64)),
        "notes.tar.gz".into(),
    ] {
        let p = brew.join(name);
        fs::write(&p, "data").unwrap();
        filetime::set_file_mtime(p, filetime::FileTime::from_unix_time(now() - 86400 * 40, 0))
            .unwrap();
    }
    struct Mock;
    impl CommandRunner for Mock {
        fn available(&self, s: &str) -> bool {
            s == "docker"
        }
    }
    assert!(
        doctor(&ctx, &Mock)
            .integrations
            .iter()
            .any(|i| i.id == "docker" && i.detected && !i.cleanup_supported)
    );
    let plan = scan(&ctx, &[], 30).unwrap();
    assert_eq!(plan.candidates.len(), 1);
    assert_eq!(clean(&ctx, plan, false).unwrap().stored_bytes, 4);
    assert!(brew.join("notes.tar.gz").exists());
}

#[test]
fn discovery_respects_platform_and_offline_policy() {
    assert_test_sandbox();
    for (platform, cache, trash, support, artifact) in [
        (
            Platform::Macos,
            "Library/Caches",
            ".Trash",
            "Library/Application Support",
            "Library/Developer/Xcode/DerivedData",
        ),
        (
            Platform::Linux,
            ".cache",
            ".local/share/Trash",
            ".local/share",
            "Projects/blog/node_modules",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let ctx = Context {
            home: dir.path().to_owned(),
            platform,
        };
        for folder in [cache, trash, support, artifact] {
            let path = ctx.home.join(folder);
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join("data"), "abc").unwrap();
        }
        let folder = ctx.home.join(cache).join("pip/http-v2/a/b/c/d/e");
        fs::create_dir_all(&folder).unwrap();
        let body = folder.join(format!("abcde{}.body", "1".repeat(51)));
        fs::write(&body, "pip").unwrap();
        filetime::set_file_mtime(
            body,
            filetime::FileTime::from_unix_time(now() - 86400 * 50, 0),
        )
        .unwrap();
        let policy = policy::Policy {
            schema_version: 1,
            providers: vec!["pip".into(), "homebrew".into(), "thumbnails".into()],
            min_age_days: 40,
            allow_downloads: false,
            max_files: 2,
            max_bytes: 50,
        };
        let report = discovery::discover(&ctx, 10, Some(policy)).unwrap();
        assert_eq!(report.categories["caches"].files, 2);
        for group in ["trash", "application_data", "development"] {
            assert_eq!(report.categories[group].files, 1)
        }
        assert_eq!(report.totals.eligible_bytes, 0);
        assert_eq!(report.decisions["excluded"].files, 1);
        assert_eq!(
            discovery::discover(&ctx, 1, None)
                .unwrap()
                .totals
                .eligible_bytes,
            3
        );
    }
}

#[test]
fn narrow_developer_caches_and_recovery_on_both_layouts() {
    assert_test_sandbox();
    for (platform, base, os) in [
        (Platform::Macos, "Library/Caches", "darwin"),
        (Platform::Linux, ".cache", "linux"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let ctx = Context {
            home: dir.path().to_owned(),
            platform,
        };
        let go = ctx.home.join(base).join("go-build/ab");
        let electron = ctx.home.join(base).join("electron").join("c".repeat(64));
        fs::create_dir_all(&go).unwrap();
        fs::create_dir_all(&electron).unwrap();
        let object = go.join(format!("{}-d", "ab".repeat(32)));
        let archive = electron.join(format!("electron-v31.1.0-{os}-arm64.zip"));
        let wrong = go.join(format!("{}-a", "ff".repeat(32)));
        let personal = electron.join("electron-vbackup-linux-x64.zip");
        for file in [&object, &archive, &wrong, &personal] {
            fs::write(file, b"cache").unwrap();
            filetime::set_file_mtime(
                file,
                filetime::FileTime::from_unix_time(now() - 86400 * 70, 0),
            )
            .unwrap();
        }
        let mut plan = scan(&ctx, &[], 30).unwrap();
        assert_eq!(plan.candidates.len(), 2);
        let mut fake = plan.clone();
        fake.candidates[0].path = wrong
            .strip_prefix(&ctx.home)
            .unwrap()
            .to_str()
            .unwrap()
            .into();
        assert!(clean(&ctx, fake, false).is_err());
        plan.candidates[0].impact = None;
        let result = clean(&ctx, plan, false).unwrap();
        assert!(result.plan.candidates[0].impact.is_some());
        assert_eq!(result.stored_bytes, 10);
        assert!(wrong.exists() && personal.exists());
        recovery::recover(&ctx, &result.batch_id.unwrap(), false, false).unwrap();
        assert!(object.exists() && archive.exists());
    }
}

#[test]
fn exploration_requires_evidence_and_equal_contents() {
    assert_test_sandbox();
    for (platform, root, launcher) in [
        (
            Platform::Macos,
            "Library/Containers",
            "Applications/Editor.app/Contents/Info.plist",
        ),
        (
            Platform::Linux,
            ".config",
            ".local/share/applications/org.example.Editor.desktop",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let ctx = Context {
            home: dir.path().to_owned(),
            platform,
        };
        let put = |name: &str, data: &str| {
            let p = ctx.home.join(name);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, data).unwrap();
            filetime::set_file_mtime(
                p,
                filetime::FileTime::from_unix_time(now() - 120 * 86400, 0),
            )
            .unwrap();
        };
        put("web/package.json", "{}");
        put("web/node_modules/x", "abc");
        put("Documents/target/only", "abd");
        put("Documents/copy", "abc");
        put(".hidden/copy", "abc");
        put("Documents/shared", "abc");
        fs::hard_link(
            ctx.home.join("Documents/shared"),
            ctx.home.join("Documents/alias"),
        )
        .unwrap();
        std::os::unix::fs::symlink(
            ctx.home.join("web/package.json"),
            ctx.home.join("Documents/Cargo.toml"),
        )
        .unwrap();
        put(&format!("{root}/org.example.Editor/settings"), "abc");
        let r = explore::explore(&ctx, Some(3)).unwrap();
        assert_eq!(r.project_artifacts.len(), 1);
        assert_eq!(r.possible_leftovers.len(), 1);
        assert_eq!(r.duplicates.len(), 1);
        assert_eq!(r.duplicates[0].paths.len(), 2);
        put(launcher, "hint");
        assert!(
            explore::explore(&ctx, None)
                .unwrap()
                .possible_leftovers
                .is_empty()
        );
    }
}

#[test]
fn duplicate_budget_skips_large_sparse_files_and_refuses_shared_directories() {
    assert_test_sandbox();
    let dir = tempfile::tempdir().unwrap();
    let ctx = Context {
        home: dir.path().to_owned(),
        platform: Platform::Linux,
    };
    let folder = ctx.home.join("Documents");
    fs::create_dir(&folder).unwrap();
    for name in ["one", "two"] {
        fs::File::create(folder.join(name))
            .unwrap()
            .set_len(600 * 1024 * 1024)
            .unwrap();
    }
    let r = explore::explore(&ctx, Some(1)).unwrap();
    assert!(r.duplicates.is_empty());
    assert!(r.issues.iter().any(|i| i.reason.contains("budget")));
    for name in ["one", "two"] {
        fs::write(folder.join(name), "identical").unwrap();
    }
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o775)).unwrap();
    let r = explore::explore(&ctx, Some(1)).unwrap();
    assert!(r.duplicates.is_empty());
    assert!(r.issues.iter().any(|i| i.reason.contains("group-writable")));
}

#[test]
fn refused_first_copy_does_not_hide_readable_duplicates() {
    use std::os::unix::fs::PermissionsExt;
    assert_test_sandbox();
    let dir = tempfile::tempdir().unwrap();
    let ctx = Context {
        home: dir.path().to_owned(),
        platform: Platform::Linux,
    };
    for name in ["Archive", "Documents", "Downloads"] {
        let folder = ctx.home.join(name);
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("a.pdf"), "same").unwrap();
    }
    fs::set_permissions(ctx.home.join("Archive"), fs::Permissions::from_mode(0o775)).unwrap();
    let r = explore::explore(&ctx, Some(1)).unwrap();
    assert_eq!(r.issues.len(), 1);
    assert_eq!(r.issues[0].path.as_deref(), Some("Archive/a.pdf"));
    assert_eq!(r.duplicates.len(), 1);
    assert_eq!(
        r.duplicates[0].paths,
        ["Documents/a.pdf", "Downloads/a.pdf"].map(std::path::PathBuf::from)
    );
}
