//! Keep the examples of `skills/truthsayer/SKILL.md` correct, because an agent
//! copies them as written.

use std::path::Path;
use std::process::{Command, Output};

const SKILL: &str = include_str!("../skills/truthsayer/SKILL.md");

fn truthsayer(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_truthsayer"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the command runs")
}

/// The text of the first code block that starts with the line `opening`.
fn block(opening: &str) -> &'static str {
    let fence = opening.trim_end_matches(char::is_alphabetic);
    let (_, rest) = SKILL.split_once(&format!("\n{opening}\n")).expect("the skill has the block");
    let (text, _) = rest.split_once(&format!("\n{fence}\n")).expect("the block has an end");
    text
}

#[test]
fn the_examples_pass_the_check() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let results = dir.path().join("bench/results");
    std::fs::create_dir_all(&results).expect("the folder is made");
    for (path, text) in [
        (dir.path().join("truthsayer.toml"), block("```toml")),
        (results.join("results.csv"), block("```csv")),
        (dir.path().join("text.md"), block("```markdown")),
        (dir.path().join("chart.md"), block("````markdown")),
    ] {
        std::fs::write(path, format!("{text}\n")).expect("the file is written");
    }

    let output = truthsayer(dir.path(), &["check"]);
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "4 tagged numbers are correct.\n");
}

#[test]
fn the_commands_parse() {
    let commands: Vec<&str> =
        SKILL.lines().filter_map(|line| line.trim().strip_prefix("truthsayer ")).collect();
    assert_eq!(commands, ["check", "update"]);
    for command in commands {
        let output = truthsayer(Path::new("."), &[command, "--config", "a.toml", "--help"]);
        assert!(output.status.success(), "`truthsayer {command}` must parse: {output:?}");
    }
}
