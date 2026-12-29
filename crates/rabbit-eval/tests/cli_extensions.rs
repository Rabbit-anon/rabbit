use std::{
    fs,
    process::Command,
};

#[test]
fn cli_accepts_official_rt_and_legacy_rabbit_source_extensions() {
    let source = "sprout main() { echo(42); }";

    for extension in ["rt", "rabbit"] {
        let path = std::env::temp_dir().join(format!(
            "rabbit-cli-extension-{}-{}.{}",
            std::process::id(),
            extension,
            extension
        ));
        fs::write(&path, source).expect("write temporary RABBIT source");

        let output = Command::new(env!("CARGO_BIN_EXE_rabbit-eval"))
            .arg(&path)
            .output()
            .expect("run rabbit-eval");

        let _ = fs::remove_file(&path);

        assert!(
            output.status.success(),
            "rabbit-eval rejected .{extension}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            output.stdout,
            b"42\n",
            "unexpected output for .{extension}"
        );
        assert!(
            output.stderr.is_empty(),
            "unexpected stderr for .{extension}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
