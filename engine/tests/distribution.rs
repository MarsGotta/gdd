use std::{fs, path::Path};

fn distribution_file(path: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    fs::read_to_string(root.join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

#[test]
fn a_release_builds_all_four_installer_assets() {
    let yaml = distribution_file(".github/workflows/release.yml");
    let workflow: serde_json::Value = serde_saphyr::from_str(&yaml).unwrap();
    assert_eq!(workflow["on"]["push"]["tags"][0], "v*");
    let jobs = &workflow["jobs"];
    assert_eq!(jobs["build"]["permissions"]["contents"], "read");
    assert_eq!(jobs["publish"]["permissions"]["contents"], "write");
    let matrix = jobs["build"]["strategy"]["matrix"]["include"]
        .as_array()
        .unwrap();
    assert_eq!(matrix.len(), 4);
    for (asset, target) in [
        ("gdd-darwin-arm64", "aarch64-apple-darwin"),
        ("gdd-darwin-x86_64", "x86_64-apple-darwin"),
        ("gdd-linux-arm64", "aarch64-unknown-linux-musl"),
        ("gdd-linux-x86_64", "x86_64-unknown-linux-musl"),
    ] {
        assert!(
            matrix
                .iter()
                .any(|entry| entry["asset"] == asset && entry["target"] == target)
        );
    }
    assert!(yaml.contains("sha256sum gdd-* > SHA256SUMS"));
}

#[test]
#[cfg(unix)]
fn the_release_workflow_leaves_published_releases_and_existing_assets_alone() {
    use std::os::unix::fs::PermissionsExt;

    let yaml = distribution_file(".github/workflows/release.yml");
    let workflow: serde_json::Value = serde_saphyr::from_str(&yaml).unwrap();
    let run = workflow["jobs"]["publish"]["steps"][1]["run"]
        .as_str()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    for asset in [
        "gdd-darwin-arm64",
        "gdd-darwin-x86_64",
        "gdd-linux-arm64",
        "gdd-linux-x86_64",
    ] {
        fs::write(dir.path().join(asset), "").unwrap();
    }
    for (name, body) in [
        ("sha256sum", "printf 'test checksums\n'"),
        (
            "gh",
            r#"if [ "$2" = view ]; then
    test "$6" = --json && test "$7" = assets,isDraft || exit 2
    test "$8" = --jq && test "$9" = '.isDraft and (.assets | length == 0)' || exit 2
    case "$TEST_RELEASE" in
      absent) echo 'release not found' >&2; exit 1 ;;
      lookup-error) echo 'error connecting to api.github.com' >&2; exit 1 ;;
      empty-draft) echo true ;;
      *) echo false ;;
    esac
else
    printf '<%s>\n' "$@"
fi"#,
        ),
    ] {
        let path = dir.path().join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let invoke = |release| {
        std::process::Command::new("/bin/sh")
            .args(["-ec", run])
            .current_dir(dir.path())
            .env("PATH", dir.path())
            .env("GITHUB_REF_NAME", "v0.24.0")
            .env("GITHUB_REPOSITORY", "owner/project")
            .env("TEST_RELEASE", release)
            .output()
            .unwrap()
    };
    for release in [
        "draft-with-assets",
        "published-with-assets",
        "empty-published",
        "lookup-error",
    ] {
        let refused = invoke(release);
        assert!(!refused.status.success(), "{refused:?}");
        assert!(refused.stdout.is_empty(), "{refused:?}");
        assert!(String::from_utf8_lossy(&refused.stderr).contains("release v0.24.0"));
    }
    for (release, action) in [("absent", "create"), ("empty-draft", "upload")] {
        let published = invoke(release);
        assert!(published.status.success(), "{published:?}");
        let stdout = String::from_utf8_lossy(&published.stdout);
        assert!(stdout.starts_with(&format!("<release>\n<{action}>\n")));
        assert!(stdout.contains("<SHA256SUMS>"));
        assert!(!stdout.contains("--clobber"));
    }
}

#[test]
#[cfg(unix)]
fn the_installer_checks_a_local_release_before_replacing_the_layer() {
    run_shell_test("engine/tests/fixtures/install-layer.sh");
}

#[cfg(unix)]
fn run_shell_test(script: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let output = std::process::Command::new("sh")
        .arg(script)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

#[test]
#[cfg(unix)]
fn the_project_workflow_judges_a_change_head_by_its_id() {
    let yaml = distribution_file("skills/gdd-prepare/assets/ci.yml");
    let workflow: serde_json::Value = serde_saphyr::from_str(&yaml).unwrap();
    let skills = distribution_file("skills/gdd/SKILL.md");
    let version = workflow["env"]["GDD_VERSION"].as_str().unwrap();
    assert!(skills.contains(&format!("version: \"{version}\"")));
    let steps = workflow["jobs"]["gdd"]["steps"].as_array().unwrap();
    let checkout = steps
        .iter()
        .find(|step| {
            step["uses"]
                .as_str()
                .is_some_and(|action| action.starts_with("actions/checkout@"))
        })
        .unwrap();
    assert_eq!(checkout["with"]["fetch-depth"], 0);
    assert!(
        checkout["with"]["ref"]
            .as_str()
            .unwrap()
            .contains("pull_request.head.sha")
    );
    assert!(yaml.contains("gdd\" verify --all"));
    assert!(yaml.contains("gdd\" gates --schedule"));
    for path in [
        "gdd/backlog.md",
        "gdd/log/blueprint.jsonl",
        "gdd/log/blueprint.engine.jsonl",
    ] {
        assert!(yaml.contains(path));
    }

    let find_change = &steps[1];
    let judge = steps
        .iter()
        .find(|step| step["name"] == "Judge the change")
        .unwrap();
    for step in [find_change, judge] {
        assert_eq!(step["if"], "github.event_name == 'pull_request'");
    }
    assert_eq!(find_change["id"], "change");
    assert_eq!(judge["env"]["CHANGE_ID"], "${{ steps.change.outputs.id }}");

    let repo = tempfile::tempdir().unwrap();
    let logs = repo.path().join("gdd/log");
    fs::create_dir_all(&logs).unwrap();
    fs::write(logs.join("empty-cart-2.jsonl"), "{}\n").unwrap();
    let tools = repo.path().join("tools");
    fs::create_dir(&tools).unwrap();
    for (name, body) in [
        ("git", "printf 'git <%s> <%s> <%s>\\n' \"$@\""),
        (
            "gdd",
            "printf 'gdd <%s> <%s> <%s> <%s> <%s> <%s>\\n' \"$@\"",
        ),
    ] {
        use std::os::unix::fs::PermissionsExt;
        let path = tools.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let output_file = repo.path().join("output");
    let invoke = |step: &serde_json::Value, branch: &str, id: &str| {
        std::process::Command::new("/bin/sh")
            .args(["-ec", step["run"].as_str().unwrap()])
            .current_dir(repo.path())
            .env("HEAD_REF", branch)
            .env("CHANGE_ID", id)
            .env("GITHUB_OUTPUT", &output_file)
            .env("RUNNER_TEMP", &tools)
            .env("PATH", &tools)
            .output()
            .unwrap()
    };
    for branch in [
        "work/other/branch",
        "docs/update",
        "work/",
        "work/Uppercase",
        "work/no-change-log",
        "",
    ] {
        let refused = invoke(find_change, branch, "");
        assert!(!refused.status.success(), "{refused:?}");
        let why = String::from_utf8_lossy(&refused.stderr);
        for phrase in [
            "not a GDD change",
            "through a GDD change",
            "own decision",
            "ship --done",
        ] {
            assert!(why.contains(phrase), "{why}");
        }
        assert!(!output_file.exists());
    }
    for branch in [
        "work/empty-cart-2",
        "gdd-build/empty-cart-2",
        "build/empty-cart-2",
    ] {
        let found = invoke(find_change, branch, "");
        assert!(found.status.success(), "{found:?}");
        let output = fs::read_to_string(&output_file).unwrap();
        let id = output.strip_prefix("id=").unwrap().trim_end();
        assert_eq!(id, "empty-cart-2");
        fs::remove_file(&output_file).unwrap();
        let judged = invoke(judge, branch, id);
        assert!(judged.status.success(), "{judged:?}");
        assert_eq!(
            String::from_utf8_lossy(&judged.stdout),
            format!(
                "git <branch> <{branch}> <HEAD>\ngdd <gates> <--at> <.> <--install> <--> <empty-cart-2>\n"
            )
        );
    }
}

#[test]
#[cfg(unix)]
fn plugin_hooks_send_only_new_usage_to_the_project_layer() {
    run_shell_test("engine/tests/fixtures/usage-hooks.sh");
}
