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
    assert_eq!(clean(&ctx, plan, false).unwrap().reclaimed_bytes, 4);
    assert!(brew.join("notes.tar.gz").exists());
}
