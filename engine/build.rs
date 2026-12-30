//! The service and the window have one version number: the one in app/Cargo.toml, which the setup uses too.
fn main() {
    let app = std::fs::read_to_string("../app/Cargo.toml").expect("app/Cargo.toml");
    let line = app
        .lines()
        .find_map(|l| l.strip_prefix("version = "))
        .expect("a version in app/Cargo.toml");
    let mut version = line.trim().trim_matches('"').to_string();
    // For tests/make-test-updates.ps1. scripts/release.ps1 recognises a test build by its address.
    let feed = std::env::var("HAYA_TEST_FEED").ok();
    assert!(
        feed.iter().all(|f| f.starts_with("http://127.0.0.1:")),
        "HAYA_TEST_FEED must be on this PC: http://127.0.0.1:<port>"
    );
    if let (Some(_), Ok(other)) = (&feed, std::env::var("HAYA_TEST_VERSION")) {
        version = other;
    }
    assert!(
        feed.is_some() || std::env::var("HAYA_TEST_CRASH").is_err(),
        "HAYA_TEST_CRASH is only for a test build"
    );
    println!("cargo:rustc-env=HAYA_VERSION={version}");
    println!("cargo:rerun-if-changed=../app/Cargo.toml");
    for var in ["HAYA_TEST_FEED", "HAYA_TEST_VERSION", "HAYA_TEST_CRASH"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
}
