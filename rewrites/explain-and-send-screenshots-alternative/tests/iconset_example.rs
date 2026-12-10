//! Runs the `iconset` example's code, so the example is tested like the library it calls.

#[path = "../examples/iconset.rs"]
mod iconset;

#[test]
fn example_writes_the_iconset_named_on_its_command_line() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("AppIcon.iconset");
    let args = ["iconset".into(), dir.clone().into_os_string()];
    iconset::run(args.into_iter()).unwrap();
    assert!(dir.join("icon_16x16.png").is_file());
    assert!(dir.join("icon_512x512@2x.png").is_file());
}

#[test]
fn example_without_a_folder_prints_its_usage() {
    let err = iconset::run(["iconset".into()].into_iter()).unwrap_err();
    assert!(err.starts_with("usage:"), "{err}");
    // The entry point is the same function over the real command line.
    let _entry: fn() -> Result<(), String> = iconset::main;
}
