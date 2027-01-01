//! Run the command on a small project.

use std::path::Path;
use std::process::Command;

use rstest::rstest;
use tempfile::TempDir;

const CONFIG: &str = "docs = [\"*.md\", \"book/**/*.md\"]\nsources = [\"data\"]\n";
const CSV: &str = "build,missed,rate\narm64,96,1.26%\nx86-64,11234,-\n";

fn project(config: &str, readme: &str) -> TempDir {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let write = |name: &str, text: &str| {
        std::fs::write(dir.path().join(name), text).expect("the file is written");
    };
    for folder in ["data", "book", "book/deep"] {
        std::fs::create_dir(dir.path().join(folder)).expect("the folder is made");
    }
    write("truthsayer.toml", config);
    write("data/results.csv", CSV);
    write("README.md", readme);
    write("book/deep/page.md", "Rate: 1.3%<!-- from results.csv: arm64 / rate -->\n");
    dir
}

/// The exit code, the standard output and the standard error.
fn truthsayer(dir: &Path, command: &str) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_truthsayer"))
        .arg(command)
        .current_dir(dir)
        .output()
        .expect("the command runs");
    let text = |bytes| String::from_utf8(bytes).expect("the output is UTF-8");
    (output.status.code(), text(output.stdout), text(output.stderr))
}

fn readme(dir: &TempDir) -> String {
    std::fs::read_to_string(dir.path().join("README.md")).expect("the README exists")
}

#[test]
fn correct_docs_pass() {
    let dir = project(CONFIG, "Missed: 96<!-- from results.csv: arm64 / missed -->\n");
    assert_eq!(
        truthsayer(dir.path(), "check"),
        (Some(0), "2 tagged numbers are correct.\n".to_owned(), String::new())
    );
}

#[test]
fn a_wrong_number_fails_and_update_corrects_it() {
    let before = "é 94<!-- from results.csv: arm64 / missed --> and \
                  9,000<!-- from results.csv: x86-64 / missed -->.\n";
    let dir = project(CONFIG, before);
    let expected = "\
README.md:1: says 94, but the source has 96 (results.csv: arm64 / missed)
README.md:1: says 9,000, but the source has 11234 (results.csv: x86-64 / missed)
2 of 3 tagged numbers have a problem.
To write the numbers of the sources into the docs, run `truthsayer update`.
";
    assert_eq!(truthsayer(dir.path(), "check"), (Some(1), expected.to_owned(), String::new()));
    assert_eq!(readme(&dir), before);

    assert_eq!(
        truthsayer(dir.path(), "update"),
        (Some(0), "Updated 2 of 3 tagged numbers.\n".to_owned(), String::new())
    );
    assert_eq!(
        readme(&dir),
        "é 96<!-- from results.csv: arm64 / missed --> and \
         11,234<!-- from results.csv: x86-64 / missed -->.\n"
    );
    assert_eq!(truthsayer(dir.path(), "check").0, Some(0));
}

#[test]
fn a_number_in_code_is_checked_and_updated() {
    let doc = |numbers: &str| {
        format!(
            "<!-- code from\n\
             b: <<results.csv: arm64 / missed % of results.csv: x86-64 / missed>>\n\
             a: <<results.csv: arm64 / missed>>, <<results.csv: arm64 / rate>>;\n\
             -->\n```text\n{numbers}\n```\n"
        )
    };
    let dir = project(CONFIG, &doc("a: 95, 1.3;\nb: 0.80"));
    let expected = "\
README.md:6: says 95, but the source has 96 (results.csv: arm64 / missed)
README.md:7: says 0.80, but the source has 0.85 \
(results.csv: arm64 / missed % of results.csv: x86-64 / missed)
2 of 4 tagged numbers have a problem.
To write the numbers of the sources into the docs, run `truthsayer update`.
";
    assert_eq!(truthsayer(dir.path(), "check"), (Some(1), expected.to_owned(), String::new()));
    assert_eq!(truthsayer(dir.path(), "update").0, Some(0));
    assert_eq!(readme(&dir), doc("a: 96, 1.3;\nb: 0.85"));
}

#[test]
fn update_reports_what_it_cannot_correct() {
    let dir = project(
        CONFIG,
        "5<!-- from results.csv: x86-64 / rate -->\n\
         5<!-- from lost.csv: a / b -->\n\
         word<!-- from results.csv: arm64 / missed -->\n\
         5<!-- from results.csv: arm64 / missed -->\n",
    );
    let expected = "\
README.md:1: says 5, but the source has `-`, which is not a number (results.csv: x86-64 / rate)
README.md:2: lost.csv: no folder of `sources` has the file `lost.csv`
README.md:3: no number comes immediately before the tag `results.csv: arm64 / missed`
Updated 1 of 5 tagged numbers.
3 of 5 tagged numbers have a problem.
";
    assert_eq!(truthsayer(dir.path(), "update"), (Some(1), expected.to_owned(), String::new()));
    assert!(readme(&dir).ends_with("\n96<!-- from results.csv: arm64 / missed -->\n"));
}

#[rstest]
#[case::unknown_key("doc = []", "is not a correct configuration")]
#[case::no_docs("docs = [\"*.txt\"]\nsources = [\"data\"]", "`*.txt` in `docs` matches no file")]
#[case::bad_pattern("docs = [\"***\"]\nsources = [\"data\"]", "is not a correct pattern")]
#[case::no_folder("docs = [\"*.md\"]\nsources = [\"lost\"]", "`lost` in `sources` is not a folder")]
#[case::no_tags("docs = [\"*.md\"]\nsources = [\"data\"]", "no tagged number")]
fn a_run_that_can_check_nothing_fails(#[case] config: &str, #[case] message: &str) {
    let dir = project(config, "No numbers.\n");
    let (code, stdout, stderr) = truthsayer(dir.path(), "check");
    assert_eq!((code, stdout.as_str()), (Some(2), ""));
    assert!(stderr.contains(message), "{stderr}");
}

#[test]
fn a_missing_configuration_fails() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (code, _, stderr) = truthsayer(dir.path(), "check");
    assert_eq!(code, Some(2));
    assert!(stderr.contains("cannot read truthsayer.toml"), "{stderr}");
}
