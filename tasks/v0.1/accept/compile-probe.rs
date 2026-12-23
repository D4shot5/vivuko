#[cfg(test)]
mod tests {
    use std::thread;

    use vivuko_testing::{compile, run};

    const RIGHT: &str = "pub fn find() -> vivuko::Result<u32> {
    Err(vivuko::not_found())
}
";

    const WRONG_TYPE: &str = "pub fn count() -> u32 {
    let likes: u32 = \"three\";
    likes
}
";

    const FROM_A_TRAIT: &str =
        "#[diagnostic::on_unimplemented(message = \"S0311: parse it first\")]
pub trait Checked {}

pub fn open(_target: impl Checked) {}

pub fn start() {
    open(\"/admin\");
}
";

    #[test]
    fn a_source_that_uses_our_crates_compiles_even_with_a_warning() -> vivuko::Result<()> {
        let unused = "pub fn idle() {\n    let left_over = 1;\n}\n";
        for source in [RIGHT, unused] {
            let compiled = compile(source)?;
            assert!(compiled.passes(), "{}", compiled.message());
            assert_eq!((compiled.code(), compiled.line()), (None, None), "{source}");
        }
        Ok(())
    }

    #[test]
    fn a_source_that_does_not_compile_gives_the_code_the_line_and_the_message() -> vivuko::Result<()>
    {
        let missing = "\n\npub fn find() {\n    vivuko::no_such_thing();\n}\n";
        let not_rust = "\npub fn broken() -> {}\n";
        for (source, code, line, message) in [
            (WRONG_TYPE, Some("E0308"), 2, "mismatched types"),
            (
                missing,
                Some("E0425"),
                4,
                "cannot find function `no_such_thing` in crate `vivuko`",
            ),
            (not_rust, None, 2, "expected type, found `{`"),
        ] {
            let compiled = compile(source)?;
            assert!(!compiled.passes(), "{source} compiled");
            assert_eq!(
                (compiled.code(), compiled.line(), compiled.message()),
                (code, Some(line), message)
            );
        }
        Ok(())
    }

    #[test]
    fn a_code_of_ours_is_given_instead_of_the_one_of_rustc() -> vivuko::Result<()> {
        let from_a_macro =
            "pub struct Post;\n\ncompile_error!(\"S0304: `delete` can't be a tool\");\n";
        for (source, code, line) in [(FROM_A_TRAIT, "S0311", 7), (from_a_macro, "S0304", 3)] {
            let compiled = compile(source)?;
            assert!(!compiled.passes(), "{source} compiled");
            assert_eq!((compiled.code(), compiled.line()), (Some(code), Some(line)));
        }
        Ok(())
    }

    #[test]
    fn probes_that_run_at_the_same_time_do_not_mix_their_results() {
        let codes: Vec<Option<String>> = thread::scope(|scope| {
            let probes = [RIGHT, WRONG_TYPE, RIGHT, WRONG_TYPE].map(|source| {
                scope.spawn(move || compile(source).unwrap().code().map(ToOwned::to_owned))
            });
            probes
                .into_iter()
                .map(|probe| probe.join().unwrap())
                .collect()
        });
        let wrong = Some("E0308".to_owned());
        assert_eq!(codes, [None, wrong.clone(), None, wrong]);
    }

    #[test]
    fn a_program_runs_and_gives_back_what_it_printed() -> vivuko::Result<()> {
        let printed = run("fn main() {\n    println!(\"{}\", vivuko::not_found().code());\n}\n")?;
        assert_eq!(printed, "R1401\n");
        assert!(run(&format!("{WRONG_TYPE}fn main() {{}}\n")).is_err());
        Ok(())
    }
}
