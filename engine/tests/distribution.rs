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
    assert_eq!(steps[0]["with"]["fetch-depth"], 0);
    assert!(
        steps[0]["with"]["ref"]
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

    let step = steps
        .iter()
        .find(|step| step["name"] == "Judge the change")
        .unwrap();
    let run = step["run"].as_str().unwrap();
    let repo = tempfile::tempdir().unwrap();
    let tools = repo.path().join("tools");
    fs::create_dir(&tools).unwrap();
    for (name, body) in [
        ("git", "printf 'git <%s> <%s> <%s>\\n' \"$@\""),
        ("gdd", "printf 'gdd <%s> <%s> <%s> <%s> <%s>\\n' \"$@\""),
    ] {
        use std::os::unix::fs::PermissionsExt;
        let path = tools.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let invoke = |branch| {
        std::process::Command::new("/bin/sh")
            .args(["-ec", run])
            .env("HEAD_REF", branch)
            .env("RUNNER_TEMP", &tools)
            .env("PATH", &tools)
            .output()
            .unwrap()
    };
    let good = invoke("work/empty-cart-2");
    assert!(good.status.success(), "{:?}", good);
    assert_eq!(
        String::from_utf8_lossy(&good.stdout),
        "git <branch> <work/empty-cart-2> <HEAD>\ngdd <gates> <--at> <.> <--> <empty-cart-2>\n"
    );
    assert!(invoke("work/other/branch").stdout.is_empty());
    assert!(invoke("docs/update").stdout.is_empty());
}

#[test]
#[cfg(unix)]
fn plugin_hooks_send_only_new_usage_to_the_project_layer() {
    run_shell_test("engine/tests/fixtures/usage-hooks.sh");
}
