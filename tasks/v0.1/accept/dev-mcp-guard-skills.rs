#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::{Value, json};
    use vivuko_testing::FixtureApp;

    const SLEEPS: &str = "#[test]
fn it_waits() {
    std::thread::sleep(std::time::Duration::from_secs(1));
    assert_eq!(1 + 1, 2);
}
";

    fn shipped() -> Vec<(String, String)> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vivuko/skills");
        let mut skills: Vec<(String, String)> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_dir())
            .map(|path| {
                let name = path.file_name().unwrap().to_str().unwrap().to_owned();
                (name, fs::read_to_string(path.join("SKILL.md")).unwrap())
            })
            .collect();
        skills.sort();
        skills
    }

    #[tokio::test]
    async fn an_agent_gets_the_same_findings_as_the_guard_command() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        let run = app.dev(&[]).await?;
        let agent = run.dev_agent();
        assert_eq!(
            agent.call("guard.run", json!({})).await?["diagnostics"],
            json!([])
        );

        app.write("tests/waits.rs", SLEEPS)?;

        let answer = agent.call("guard.run", json!({})).await?;
        assert_eq!(answer["diagnostics"][0]["code"], "G3-SLEEP-IN-TEST");
        assert_eq!(answer["diagnostics"][0]["location"]["line"], 3);
        let printed = app.run(&["guard", "--fast", "--json"])?;
        let printed: Value = serde_json::from_str(printed.stdout()).unwrap();
        assert_eq!(answer["diagnostics"], printed["diagnostics"]);
        Ok(())
    }

    #[tokio::test]
    async fn every_shipped_skill_is_a_prompt_and_a_resource_with_its_text() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        let run = app.dev(&[]).await?;
        let agent = run.dev_agent();
        let skills = shipped();
        assert!(skills.iter().any(|(name, _)| name == "vivuko-guard-fix"));

        let names: Vec<String> = skills.iter().map(|(name, _)| name.clone()).collect();
        assert_eq!(agent.prompts().await?, names);
        let addresses: Vec<String> = names.iter().map(|name| format!("skill://{name}")).collect();
        assert_eq!(agent.resources().await?, addresses);
        for (name, text) in &skills {
            assert_eq!(&agent.prompt(name).await?, text, "{name}");
            let address = format!("skill://{name}");
            assert_eq!(&agent.resource(&address).await?, text, "{name}");
        }
        Ok(())
    }

    #[tokio::test]
    async fn a_skill_address_cannot_reach_another_file_of_the_app() -> vivuko::Result<()> {
        let app = FixtureApp::copy("minimal")?;
        let run = app.dev(&[]).await?;
        let agent = run.dev_agent();

        for address in ["skill://no-such-skill", "skill://../../Vivuko.toml"] {
            assert!(agent.resource(address).await.is_err(), "{address}");
        }
        assert!(agent.prompt("no-such-skill").await.is_err());
        Ok(())
    }
}
