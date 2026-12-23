#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::Path;
    use std::process::{Command, Output};

    use tempfile::{Builder, NamedTempFile, TempDir};

    fn test_db(args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
        command.arg("test-db").args(args);
        command
    }

    fn lines(output: &Output) -> Vec<&str> {
        str::from_utf8(&output.stdout).unwrap().lines().collect()
    }

    fn place(folder: &Path, name: &str, text: &str) -> NamedTempFile {
        std::fs::create_dir_all(folder).unwrap();
        let mut file = Builder::new()
            .prefix(name)
            .rand_bytes(0)
            .tempfile_in(folder)
            .unwrap();
        file.write_all(text.as_bytes()).unwrap();
        file
    }

    fn print_for(local: &str, ci: &str) -> Output {
        let repo = TempDir::new().unwrap();
        let compose = format!(
            "services:
  postgres:
    image: {local}
    environment: {{ POSTGRES_USER: vivuko, POSTGRES_PASSWORD: vivuko, POSTGRES_DB: vivuko_test }}
    ports: [\"5432:5432\"]
"
        );
        let workflow = format!(
            "jobs:
  test:
    services:
      postgres:
        image: {ci}
"
        );
        let _compose = place(repo.path(), "docker-compose.test.yml", &compose);
        let _workflow = place(&repo.path().join(".github/workflows"), "ci.yml", &workflow);
        test_db(&["--print", "--root", repo.path().to_str().unwrap()])
            .output()
            .unwrap()
    }

    #[test]
    fn tests_here_and_in_ci_use_postgres_18() {
        let output = test_db(&["--print"]).output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            lines(&output),
            [
                "postgres:18-alpine",
                "postgres://vivuko:vivuko@127.0.0.1:5432/vivuko_test"
            ]
        );
    }

    #[test]
    fn a_ci_job_with_another_postgres_is_refused_and_both_are_named() {
        let same = print_for("postgres:19-alpine", "postgres:19-alpine");
        assert_eq!(same.status.code(), Some(0));
        assert_eq!(lines(&same)[0], "postgres:19-alpine");

        let different = print_for("postgres:18-alpine", "postgres:17-alpine");
        assert_eq!(different.status.code(), Some(1));
        let reason = String::from_utf8(different.stderr).unwrap();
        for image in ["postgres:18-alpine", "postgres:17-alpine"] {
            assert!(reason.contains(image), "{image}: {reason}");
        }
    }

    #[test]
    fn a_machine_without_docker_is_told_that_docker_is_missing() {
        let output = test_db(&[]).env("PATH", "").output().unwrap();
        assert_eq!(output.status.code(), Some(3));
        let reason = String::from_utf8(output.stderr).unwrap();
        assert!(reason.contains("docker"), "{reason}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn one_command_starts_a_postgres_that_answers_and_can_be_repeated() {
        for _ in 0..2 {
            let output = test_db(&[]).output().unwrap();
            assert_eq!(output.status.code(), Some(0));
            let url = lines(&output)[1];
            let address = url.split(['@', '/']).nth(3).unwrap();

            let mut stream = std::net::TcpStream::connect(address).unwrap();
            let ask_for_tls = [0, 0, 0, 8, 4, 210, 22, 47];
            stream.write_all(&ask_for_tls).unwrap();
            let mut answer = [0];
            std::io::Read::read_exact(&mut stream, &mut answer).unwrap();
            assert_eq!(answer, *b"N");
        }
    }
}
