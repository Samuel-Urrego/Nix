mod support;

use nix_core::release::{
    create_release_manifest, load_release_manifest, normalize_relative_path,
    validate_release_manifest, verify_release_manifest, write_release_manifest,
    CreateReleaseManifestOptions, VerifyReleaseManifestOptions,
};
use serde_json::json;
use support::{test_context, write_file};

#[test]
fn release_manifest_records_compatibility_sorted_files_and_checksums() {
    let ctx = test_context();
    let dist = ctx.root.join("dist");
    std::fs::create_dir_all(&dist).unwrap();
    write_file(&dist.join("b.txt"), "bravo");
    write_file(&dist.join("nested").join("a.txt"), "alpha");
    write_file(&dist.join("excluded.txt"), "skip");
    let manifest = create_release_manifest(&CreateReleaseManifestOptions {
        dist_directory: dist.clone(),
        version: "0.2.1".to_string(),
        generated_at: Some("2026-01-01T00:00:00.000Z".to_string()),
        excluded_paths: vec!["excluded.txt".to_string()],
    })
    .unwrap();
    assert_eq!(manifest.schema_version, 1);
    assert_eq!(manifest.name, "nix-ai-stack");
    assert_eq!(manifest.version, "0.2.1");
    assert_eq!(manifest.generated_at, "2026-01-01T00:00:00.000Z");
    assert_eq!(manifest.compatibility.stack_state_schema, 1);
    assert_eq!(manifest.compatibility.config_file, "config.json");
    assert_eq!(manifest.compatibility.runtime, "rust-stable");
    assert_eq!(manifest.compatibility.platforms, vec!["windows"]);
    assert_eq!(manifest.compatibility.agents, vec!["opencode", "codex"]);
    let paths: Vec<&str> = manifest
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(paths, vec!["b.txt", "nested/a.txt"]);
    let a = manifest
        .files
        .iter()
        .find(|file| file.path == "nested/a.txt")
        .unwrap();
    assert_eq!(a.bytes, 5);
    assert_eq!(a.sha256, nix_core::paths::sha256_hex(b"alpha"));
    let path = write_release_manifest(
        &manifest,
        &ctx.root.join("dist").join("release-manifest.json"),
    )
    .unwrap();
    assert_eq!(
        load_release_manifest(std::path::Path::new(&path)).unwrap(),
        manifest
    );

    assert!(create_release_manifest(&CreateReleaseManifestOptions {
        dist_directory: dist.clone(),
        version: "1.2".to_string(),
        generated_at: None,
        excluded_paths: vec![],
    })
    .is_err());
}

#[test]
fn verify_manifest_reports_missing_modified_and_extra_files() {
    let ctx = test_context();
    let dist = ctx.root.join("dist");
    std::fs::create_dir_all(&dist).unwrap();
    write_file(&dist.join("a.txt"), "alpha");
    write_file(&dist.join("b.txt"), "bravo");
    let manifest = create_release_manifest(&CreateReleaseManifestOptions {
        dist_directory: dist.clone(),
        version: "0.2.1".to_string(),
        generated_at: Some("2026-01-01T00:00:00.000Z".to_string()),
        excluded_paths: vec![],
    })
    .unwrap();
    let ok = verify_release_manifest(&dist, &manifest, &VerifyReleaseManifestOptions::default())
        .unwrap();
    assert!(ok.ok);

    std::fs::remove_file(dist.join("a.txt")).unwrap();
    write_file(&dist.join("b.txt"), "changed!");
    write_file(&dist.join("c.txt"), "extra");
    let result =
        verify_release_manifest(&dist, &manifest, &VerifyReleaseManifestOptions::default())
            .unwrap();
    assert!(!result.ok);
    assert_eq!(result.missing, vec!["a.txt"]);
    assert_eq!(result.modified, vec!["b.txt"]);
    assert_eq!(result.extra, vec!["c.txt"]);
}

#[test]
fn invalid_release_manifests_are_rejected() {
    let base = json!({
        "schemaVersion": 1,
        "name": "nix-ai-stack",
        "version": "0.2.1",
        "generatedAt": "2026-01-01T00:00:00.000Z",
        "compatibility": {
            "stackStateSchema": 1,
            "configFile": "config.json",
            "runtime": "rust-stable",
            "platforms": ["windows"],
            "agents": ["opencode", "codex"]
        },
        "files": [
            { "path": "a.txt", "bytes": 1, "sha256": "0".repeat(64) }
        ]
    });
    assert!(validate_release_manifest(&base).is_ok());

    let cases = [
        json!({"schemaVersion": 2}),
        json!({"name": "other"}),
        json!({"version": "v0.2.1"}),
        json!({"generatedAt": ""}),
        json!({"compatibility": {"stackStateSchema": 2}}),
        json!({"compatibility": {"runtime": "node"}}),
        json!({"compatibility": {"platforms": ["linux"]}}),
        json!({"files": {}}),
        json!({"files": [{"path": "../escape", "bytes": 1, "sha256": "0".repeat(64)}]}),
        json!({"files": [{"path": "a.txt", "bytes": -1, "sha256": "0".repeat(64)}]}),
        json!({"files": [{"path": "a.txt", "bytes": 1, "sha256": "xyz"}]}),
        json!({"files": [
            {"path": "a.txt", "bytes": 1, "sha256": "0".repeat(64)},
            {"path": "a.txt", "bytes": 1, "sha256": "0".repeat(64)}
        ]}),
    ];
    for (index, case) in cases.iter().enumerate() {
        let mut merged = base.clone();
        if let Some(object) = case.as_object() {
            for (key, value) in object {
                merged[key] = value.clone();
            }
        }
        assert!(
            validate_release_manifest(&merged).is_err(),
            "case {index} should fail: {merged}"
        );
    }
    assert!(validate_release_manifest(&json!([])).is_err());
    assert!(normalize_relative_path("./a/b.txt").is_ok());
    assert!(normalize_relative_path("a\\b.txt").is_ok());
    assert!(normalize_relative_path("/absolute").is_err());
    assert!(normalize_relative_path("C:/absolute").is_err());
    assert!(normalize_relative_path("a//b").is_err());
}
