use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::PathBuf,
};
use unleech::{platform::Platform, *};
const CARGO: &str = ".cargo/registry/cache/index.crates.io-1949cf8c6b5b557f/syn-2.0.70.crate";
const GRADLE: &str = ".gradle/wrapper/dists/gradle-8.9-bin/hash/gradle-8.9-bin.zip";
fn fixture() -> (tempfile::TempDir, Context) {
    assert_test_sandbox();
    let dir = tempfile::tempdir().unwrap();
    let ctx = Context {
        home: dir.path().to_owned(),
        platform: Platform::Linux,
    };
    (dir, ctx)
}
fn old(ctx: &Context, name: &str) -> PathBuf {
    let file = ctx.home.join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, b"old").unwrap();
    filetime::set_file_mtime(
        &file,
        filetime::FileTime::from_unix_time(now() - 40 * 86400, 0),
    )
    .unwrap();
    file
}
fn plan(ctx: &Context) -> Plan {
    scan(ctx, &[], 30).unwrap()
}
#[test]
fn aggregate_and_repeat() {
    let (_dir, c) = fixture();
    old(&c, CARGO);
    old(&c, GRADLE);
    let p = plan(&c);
    assert_eq!(p.total_bytes, 6);
    assert_eq!(clean(&c, p, false).unwrap().removed.len(), 2);
    assert_eq!(plan(&c).total_bytes, 0);
}
#[test]
fn dry_run_preserves_data() {
    let (_dir, c) = fixture();
    let f = old(&c, CARGO);
    let r = clean(&c, plan(&c), true).unwrap();
    assert_eq!(r.eligible_bytes, 3);
    assert_eq!(r.reclaimed_bytes, 0);
    assert_eq!(fs::read(f).unwrap(), b"old");
}
#[test]
fn recent_unknown_and_shared_files() {
    let (_dir, c) = fixture();
    old(&c, ".cache/pip/secrets");
    let f = old(&c, CARGO);
    fs::hard_link(f, c.home.join("keep")).unwrap();
    fs::write(old(&c, GRADLE), "new").unwrap();
    assert!(plan(&c).candidates.is_empty());
}
#[test]
fn special_files_never_opened() {
    let (_dir, c) = fixture();
    let f = old(&c, CARGO);
    fs::remove_file(&f).unwrap();
    rustix::fs::mkfifoat(rustix::fs::CWD, &f, rustix::fs::Mode::RUSR).unwrap();
    assert!(plan(&c).candidates.is_empty());
}
#[test]
fn symlink_home_rejected() {
    let (_dir, mut c) = fixture();
    let link = c.home.join("link");
    symlink(&c.home, &link).unwrap();
    c.home = link;
    assert!(scan(&c, &[], 30).is_err());
}
#[test]
fn swapped_leaf_and_ancestor() {
    for leaf in [true, false] {
        let (_dir, c) = fixture();
        let file = old(&c, CARGO);
        let p = plan(&c);
        let target = if leaf {
            file.clone()
        } else {
            file.parent().unwrap().to_owned()
        };
        let backup = c.home.join("backup");
        fs::rename(&target, &backup).unwrap();
        symlink(&backup, &target).unwrap();
        let report = clean(&c, p, false).unwrap();
        assert_eq!(report.issues.len(), 1);
        assert!(file.exists());
    }
}
#[test]
fn stale_entry_isolated() {
    let (_dir, c) = fixture();
    let file = old(&c, CARGO);
    old(&c, GRADLE);
    let p = plan(&c);
    fs::write(&file, "different").unwrap();
    let r = clean(&c, p, false).unwrap();
    assert_eq!(r.issues.len(), 1);
    assert_eq!(r.removed, vec![GRADLE]);
    assert!(file.exists());
}
#[test]
fn forged_plan_fails_before_deletion() {
    let (_dir, c) = fixture();
    let file = old(&c, CARGO);
    old(&c, GRADLE);
    for bad in [
        "../outside",
        "/etc/passwd",
        "Documents/a",
        ".cargo/registry/cache/../keep",
        ".cargo/registry/cache/x/readme",
    ] {
        let mut p = plan(&c);
        p.candidates[1].path = bad.into();
        assert!(clean(&c, p, false).is_err());
        assert!(file.exists());
    }
}
#[test]
fn protected_roots() {
    let (_dir, mut c) = fixture();
    for root in [
        "/", "/Users", "/home", "/etc", "/usr", "/var", "/tmp", "relative",
    ] {
        c.home = root.into();
        assert!(scan(&c, &[], 30).is_err());
    }
}
#[test]
fn blocked_provider_does_not_hide_others() {
    let (_dir, c) = fixture();
    old(&c, CARGO);
    old(&c, GRADLE);
    let dir = c.home.join(".cargo");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
    let p = plan(&c);
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(p.issues.len(), 1);
    assert_eq!(p.candidates.len(), 1);
}
#[test]
fn depth_limit_reported() {
    let (_dir, c) = fixture();
    old(&c, &format!(".cache/pip/{}file", "x/".repeat(66)));
    assert!(plan(&c).issues.iter().any(|i| i.reason.contains("limit")));
}
#[test]
fn selection_and_summary_revalidation() {
    let (_dir, c) = fixture();
    old(&c, CARGO);
    old(&c, GRADLE);
    let mut p = scan(&c, &["cargo".into()], 30).unwrap();
    p.total_bytes = 999;
    p.providers.clear();
    p.candidates[0].reason = "bogus".into();
    let r = clean(&c, p, true).unwrap();
    assert_eq!(r.plan.total_bytes, 3);
    assert_ne!(r.plan.candidates[0].reason, "bogus");
}

#[test]
fn undo_keeps_replacements_and_retries_only_conflicts() {
    let (_dir, c) = fixture();
    let f = old(&c, CARGO);
    let g = old(&c, GRADLE);
    let id = clean(&c, plan(&c), false).unwrap().batch_id.unwrap();
    fs::write(&f, "replacement").unwrap();
    let report = recovery::recover(&c, &id, false, false).unwrap();
    assert_eq!(report.paths, vec![GRADLE]);
    assert_eq!(report.issues.len(), 1);
    assert_eq!(fs::read(g).unwrap(), b"old");
    assert_eq!(fs::read(&f).unwrap(), b"replacement");
    fs::rename(&f, c.home.join("keep")).unwrap();
    assert_eq!(
        recovery::recover(&c, &id, false, false).unwrap().paths,
        vec![CARGO]
    );
    assert_eq!(fs::read(f).unwrap(), b"old");
    assert!(recovery::history(&c).unwrap().is_empty());
}
#[test]
fn recovery_resists_link_substitution_and_stale_payloads() {
    let (_dir, c) = fixture();
    let file = old(&c, CARGO);
    let root = c.home.join(".unleech-recovery");
    symlink(&c.home, &root).unwrap();
    assert!(clean(&c, plan(&c), false).is_err());
    assert!(file.exists());
    fs::remove_file(&root).unwrap();
    let id = clean(&c, plan(&c), false).unwrap().batch_id.unwrap();
    let payload = root.join(&id).join("0");
    symlink(&payload, &file).unwrap();
    assert_eq!(
        recovery::recover(&c, &id, false, false)
            .unwrap()
            .issues
            .len(),
        1
    );
    fs::remove_file(&file).unwrap();
    fs::write(&payload, "changed").unwrap();
    assert_eq!(
        recovery::recover(&c, &id, true, false)
            .unwrap()
            .issues
            .len(),
        1
    );
    assert!(payload.exists());
}
#[test]
fn recovery_outlives_plan_and_rejects_tampering() {
    let (_dir, c) = fixture();
    let file = old(&c, CARGO);
    clean(&c, plan(&c), true).unwrap();
    assert!(!c.home.join(".unleech-recovery").exists());
    let id = clean(&c, plan(&c), false).unwrap().batch_id.unwrap();
    let dir = c.home.join(".unleech-recovery").join(&id);
    let lock = fs::File::open(&dir).unwrap();
    lock.try_lock().unwrap();
    assert!(recovery::recover(&c, &id, true, false).is_err());
    drop(lock);
    let manifest = dir.join("plan.json");
    let mut saved: Plan = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    saved.generated_at -= 86400 * 7;
    saved.candidates[0].path = "../outside".into();
    fs::write(&manifest, serde_json::to_vec(&saved).unwrap()).unwrap();
    assert!(recovery::recover(&c, &id, false, false).is_err());
    saved.candidates[0].path = CARGO.into();
    fs::write(&manifest, serde_json::to_vec(&saved).unwrap()).unwrap();
    assert_eq!(recovery::recover(&c, &id, false, false).unwrap().bytes, 3);
    assert!(file.exists());
}

#[test]
fn recovery_survives_device_renumbering_only() {
    for purge in [false, true] {
        let (_dir, c) = fixture();
        let source = old(&c, CARGO);
        let id = clean(&c, plan(&c), false).unwrap().batch_id.unwrap();
        let dir = c.home.join(".unleech-recovery").join(&id);
        let manifest = dir.join("plan.json");
        let mut saved: Plan = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        saved.candidates[0].fingerprint.device ^= 1;
        let original = saved.candidates[0].fingerprint.clone();
        for field in 0..3 {
            let mut changed = original.clone();
            match field {
                0 => changed.inode ^= 1,
                1 => changed.modified_seconds -= 1,
                _ => changed.bytes += 1,
            }
            saved.candidates[0].fingerprint = changed;
            fs::write(&manifest, serde_json::to_vec(&saved).unwrap()).unwrap();
            assert!(
                !recovery::recover(&c, &id, purge, false)
                    .unwrap()
                    .issues
                    .is_empty()
            );
            assert!(dir.join("0").exists());
        }
        saved.candidates[0].fingerprint = original;
        fs::write(&manifest, serde_json::to_vec(&saved).unwrap()).unwrap();
        assert_eq!(recovery::recover(&c, &id, purge, false).unwrap().bytes, 3);
        assert_eq!(source.exists(), !purge);
    }
}
#[test]
fn shared_directory_is_metadata_only() {
    let (_dir, c) = fixture();
    let file = old(&c, CARGO);
    let snapshot = plan(&c);
    for mode in [0o775, 0o777] {
        fs::set_permissions(c.home.join(".cargo"), fs::Permissions::from_mode(mode)).unwrap();
        let p = plan(&c);
        assert!(p.candidates.is_empty());
        assert!(!p.issues.is_empty());
        let inventory = discovery::discover(&c, 5, None).unwrap();
        assert_eq!(inventory.totals.files, usize::from(mode == 0o775));
        assert_eq!(inventory.totals.eligible_bytes, 0);
    }
    assert!(clean(&c, snapshot, false).unwrap().removed.is_empty());
    assert!(file.exists());
}
