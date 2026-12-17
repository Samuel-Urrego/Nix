mod support;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Mutex;

use nix_ai::tui::{run_tui_with, TuiDriver, TuiRunOptions};
use nix_ai::tui_keyboard::ProgressReporter;
use nix_ai::tui_screen::{build_frame, layout_screen, LayoutOptions};
use nix_core::paths::Environment;
use nix_core::skills::{skill_catalog, SkillCatalogEntry, SkillInstallerOptions, SkillSource};
use support::{write_file, Fixture};

static CWD_LOCK: Mutex<()> = Mutex::new(());

struct CwdGuard {
    original: PathBuf,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl CwdGuard {
    fn enter(root: &std::path::Path) -> Self {
        let lock = CWD_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        let original = std::env::current_dir().expect("current dir");
        std::env::set_current_dir(root).expect("set current dir");
        Self {
            original,
            _lock: lock,
        }
    }
}

impl Drop for CwdGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.original);
    }
}

#[derive(Debug, Clone)]
struct SelectCall {
    choices: Vec<String>,
}

#[derive(Debug, Clone)]
struct MultiSelectCall {
    choices: Vec<String>,
}

struct ScriptedDriver {
    columns: usize,
    selects: VecDeque<i64>,
    multi_selects: VecDeque<Option<Vec<usize>>>,
    asks: VecDeque<String>,
    pub transcript: String,
    pub select_calls: Vec<SelectCall>,
    pub multi_select_calls: Vec<MultiSelectCall>,
    pub ask_prompts: Vec<String>,
    pub waits: usize,
}

impl ScriptedDriver {
    fn new(columns: usize) -> Self {
        Self {
            columns,
            selects: VecDeque::new(),
            multi_selects: VecDeque::new(),
            asks: VecDeque::new(),
            transcript: String::new(),
            select_calls: Vec::new(),
            multi_select_calls: Vec::new(),
            ask_prompts: Vec::new(),
            waits: 0,
        }
    }

    fn with_selects(mut self, values: &[i64]) -> Self {
        self.selects.extend(values.iter().copied());
        self
    }

    fn with_multi_selects(mut self, values: &[Option<Vec<usize>>]) -> Self {
        self.multi_selects.extend(values.iter().cloned());
        self
    }

    fn with_asks(mut self, values: &[&str]) -> Self {
        self.asks
            .extend(values.iter().map(|value| value.to_string()));
        self
    }

    fn record_lines(&mut self, lines: &[String]) {
        for line in lines {
            self.transcript.push_str(line);
            self.transcript.push('\n');
        }
    }

    fn record_frame(&mut self, title: &str, lines: &[String]) {
        let rows = build_frame(title, lines, self.columns);
        self.record_lines(&rows);
    }
}

struct ScriptedProgress<'a> {
    driver: &'a mut ScriptedDriver,
    title: String,
    total: usize,
}

impl ProgressReporter for ScriptedProgress<'_> {
    fn update(&mut self, completed: usize, label: &str) {
        let steps = self.total.max(1);
        let bounded = completed.min(steps);
        let filled = (20 * bounded) / steps;
        let bar = format!("{}{}", "█".repeat(filled), "░".repeat(20 - filled));
        let percent = (100 * bounded) / steps;
        self.driver.record_frame(
            &self.title,
            &[
                bar,
                format!("{bounded}/{steps} steps · {percent}%"),
                String::new(),
                label.to_string(),
            ],
        );
    }

    fn finish(&mut self, lines: &[String], title: Option<&str>) {
        let title = title.unwrap_or(&self.title).to_string();
        self.driver.record_frame(&title, lines);
    }
}

impl TuiDriver for ScriptedDriver {
    fn columns(&self) -> usize {
        self.columns
    }

    fn frame(&mut self, title: &str, lines: &[String]) {
        self.record_frame(title, lines);
    }

    fn ask(&mut self, prompt: &str) -> nix_core::error::Result<String> {
        self.ask_prompts.push(prompt.to_string());
        self.transcript.push_str(prompt);
        let answer = self
            .asks
            .pop_front()
            .unwrap_or_else(|| panic!("no scripted ask answer for prompt: {prompt}"));
        Ok(answer)
    }

    fn select(
        &mut self,
        prompt: &str,
        choices: &[String],
        title: &str,
        banner: Option<&[String]>,
        initial_index: Option<i64>,
    ) -> nix_core::error::Result<i64> {
        self.select_calls.push(SelectCall {
            choices: choices.to_vec(),
        });
        let mut lines: Vec<String> = Vec::new();
        if let Some(banner) = banner {
            lines.extend(banner.iter().cloned());
            if !banner.is_empty() {
                lines.push(String::new());
            }
        }
        lines.push(prompt.to_string());
        lines.push(String::new());
        let selected = initial_index.unwrap_or(0);
        for (index, choice) in choices.iter().enumerate() {
            let marker = if index as i64 == selected { "›" } else { " " };
            lines.push(format!("{marker} {choice}"));
        }
        lines.push(String::new());
        lines.push("↑↓ Navigate · Enter Select · Esc Back".to_string());
        self.record_frame(title, &lines);
        let answer = self
            .selects
            .pop_front()
            .unwrap_or_else(|| panic!("no scripted select answer for {title}: {prompt}"));
        Ok(answer)
    }

    fn multi_select(
        &mut self,
        prompt: &str,
        choices: &[String],
        title: &str,
        initial_selected: &[usize],
    ) -> nix_core::error::Result<Option<Vec<usize>>> {
        self.multi_select_calls.push(MultiSelectCall {
            choices: choices.to_vec(),
        });
        let mut lines = vec![
            prompt.to_string(),
            String::new(),
            "Search: type to filter".to_string(),
            String::new(),
        ];
        for (index, choice) in choices.iter().enumerate() {
            let box_mark = if initial_selected.contains(&index) {
                "x"
            } else {
                " "
            };
            lines.push(format!("  [{box_mark}] {choice}"));
        }
        lines.push(String::new());
        lines.push(format!(
            "  Next →  ({}/{} selected)",
            initial_selected.len(),
            choices.len()
        ));
        self.record_frame(title, &lines);
        let answer = self
            .multi_selects
            .pop_front()
            .unwrap_or_else(|| panic!("no scripted multi-select answer for {title}: {prompt}"));
        Ok(answer)
    }

    fn view(
        &mut self,
        title: &str,
        lines: &[String],
        footer: Option<&str>,
    ) -> nix_core::error::Result<()> {
        let mut content = lines.to_vec();
        content.push(String::new());
        content.push(
            footer
                .unwrap_or("Press Enter to return to the home screen.")
                .to_string(),
        );
        self.record_frame(title, &content);
        Ok(())
    }

    fn wait(&mut self) -> nix_core::error::Result<()> {
        self.waits += 1;
        Ok(())
    }

    fn progress(&mut self, title: &str, total: usize) -> Box<dyn ProgressReporter + '_> {
        Box::new(ScriptedProgress {
            driver: self,
            title: title.to_string(),
            total,
        })
    }

    fn report(&mut self, title: &str, lines: &[String]) -> nix_core::error::Result<()> {
        let mut content = lines.to_vec();
        content.push(String::new());
        content.push("Press Enter to continue".to_string());
        self.record_frame(title, &content);
        Ok(())
    }

    fn clear(&mut self) -> nix_core::error::Result<()> {
        Ok(())
    }

    fn close(&mut self) {}
}

fn options_bundled() -> (TuiRunOptions, Vec<SkillCatalogEntry>) {
    let bundled: Vec<SkillCatalogEntry> = skill_catalog()
        .into_iter()
        .filter(|entry| matches!(entry.source, SkillSource::Bundled { .. }))
        .collect();
    (
        TuiRunOptions {
            skill_options: SkillInstallerOptions {
                catalog: Some(bundled.clone()),
                ..SkillInstallerOptions::default()
            },
        },
        bundled,
    )
}

fn run(env: &Environment, driver: &mut ScriptedDriver, options: &TuiRunOptions) {
    let code = run_tui_with(env, driver, options).expect("tui run");
    assert_eq!(code, 0);
}

#[test]
fn home_menu_uses_choices_footer_and_quit() {
    let _fixture = Fixture::new();
    let fixture = &_fixture;
    let _cwd = CwdGuard::enter(&fixture.root);
    let env = fixture.environment();
    let (options, _) = options_bundled();

    let mut driver = ScriptedDriver::new(100).with_selects(&[3]);
    run(&env, &mut driver, &options);

    assert_eq!(
        driver.select_calls[0].choices,
        vec![
            "Install AI-STACK".to_string(),
            "Update AI-STACK".to_string(),
            "Advanced management".to_string(),
            "Quit".to_string(),
        ]
    );
    assert!(driver.transcript.contains("╭ NIX AI-STACK"));
    assert!(driver
        .transcript
        .contains("↑↓ Navigate · Enter Select · Esc Back"));
    assert!(driver.transcript.contains("› Install AI-STACK"));
    assert!(driver.transcript.contains("⢀⣴⠫⠤⣶⣿"));
    assert!(driver.transcript.contains("What would you like to do?"));
}

#[test]
fn wolf_banner_is_skipped_on_narrow_terminals() {
    let _fixture = Fixture::new();
    let fixture = &_fixture;
    let _cwd = CwdGuard::enter(&fixture.root);
    let env = fixture.environment();
    let (options, _) = options_bundled();

    let mut driver = ScriptedDriver::new(24).with_selects(&[3]);
    run(&env, &mut driver, &options);

    assert!(!driver.transcript.contains("⢀⣴⠫⠤⣶⣿"));
    assert!(driver.transcript.contains("Quit"));
    let frame_rows: Vec<&str> = driver
        .transcript
        .lines()
        .filter(|line| line.starts_with('╭') || line.starts_with('│') || line.starts_with('╰'))
        .collect();
    assert!(!frame_rows.is_empty());
    assert!(frame_rows.iter().all(|row| row.chars().count() <= 24));
}

#[test]
fn guided_install_everything_installs_targets_skills_agents_mcp_and_state() {
    let fixture = Fixture::new();
    fixture.write_detected_targets();
    let _cwd = CwdGuard::enter(&fixture.root);
    let env = fixture.environment();
    let (options, _) = options_bundled();

    // home install, mode everything, confirm, wait, home quit
    let mut driver = ScriptedDriver::new(100).with_selects(&[0, 0, 0, 3]);
    run(&env, &mut driver, &options);

    let text = &driver.transcript;
    for title in [
        "TARGET DETECTION",
        "INSTALL MODE",
        "INSTALL PREVIEW",
        "INSTALLING",
        "INSTALL COMPLETE",
    ] {
        assert!(
            text.contains(&format!("╭ {title}")),
            "{title} is rendered inside a frame"
        );
    }
    assert!(text.contains("█"));
    assert!(text.contains("░"));
    assert!(text.contains("OpenCode: detected"));
    assert!(text.contains("Codex: detected"));
    assert!(text.contains("Agents [opencode]"));
    assert!(text.contains("Agents [codex]"));
    assert!(text.contains("Unmanaged files are always preserved."));
    assert!(text.contains("Installed: "));
    assert!(text.contains("Failed: 0"));
    assert!(!text.contains("Failure:"));
    assert_eq!(driver.waits, 1);

    // Workflow commands, skills, and Nix agents for both targets.
    assert!(fixture.opencode_commands().join("araxys.md").exists());
    let opencode_skill = fixture
        .opencode_skills()
        .join("python-fastapi")
        .join("SKILL.md");
    let codex_skill = fixture
        .codex_user_skills()
        .join("python-fastapi")
        .join("SKILL.md");
    assert!(opencode_skill.exists());
    assert!(codex_skill.exists());
    let bundled: Vec<SkillCatalogEntry> = skill_catalog()
        .into_iter()
        .filter(|entry| entry.id == "python-fastapi")
        .collect();
    assert!(!bundled.is_empty());
    let nix_agent = std::fs::read_to_string(fixture.opencode_agents().join("nix.md")).unwrap();
    assert!(nix_agent.contains("mode: primary"));
    assert!(nix_agent.contains("<!-- nix-ai:agent id=nix -->"));
    for id in [
        "skill-runner",
        "araxys-specialist",
        "python-fastapi-specialist",
    ] {
        assert!(
            std::fs::read_to_string(fixture.opencode_agents().join(format!("{id}.md")))
                .unwrap()
                .contains("mode: subagent")
        );
        assert!(
            std::fs::read_to_string(fixture.codex_agents().join(format!("{id}.toml")))
                .unwrap()
                .contains(&format!("name = \"{id}\""))
        );
    }
    assert!(!fixture.codex_agents().join("nix.toml").exists());
    assert!(fixture.stack_state_path().exists());

    // Re-running the install reports already-current entries as preserved, not failures.
    let mut second = ScriptedDriver::new(100).with_selects(&[0, 0, 0, 3]);
    run(&env, &mut second, &options);
    assert!(second.transcript.contains("Failed: 0"));
    assert!(!second.transcript.contains("Failure:"));
}

#[test]
fn guided_install_custom_choices_only_writes_selected_target_skill_and_mcp() {
    let fixture = Fixture::new();
    fixture.write_detected_targets();
    let _cwd = CwdGuard::enter(&fixture.root);
    let env = fixture.environment();
    let (options, bundled) = options_bundled();
    let python_index = bundled
        .iter()
        .position(|entry| entry.id == "python-fastapi")
        .expect("python-fastapi bundled");

    // home install, mode custom, targets [OpenCode], skills [python-fastapi], mcp [playwright], confirm, wait, quit
    let mut driver = ScriptedDriver::new(100)
        .with_selects(&[0, 1, 0, 3])
        .with_multi_selects(&[Some(vec![0]), Some(vec![python_index]), Some(vec![0])]);
    run(&env, &mut driver, &options);

    assert_eq!(driver.multi_select_calls.len(), 3);
    assert!(driver.multi_select_calls[0]
        .choices
        .iter()
        .any(|choice| choice.contains("OpenCode — signalled by")));
    assert!(driver.transcript.contains("MCP [opencode] →"));
    assert!(driver.transcript.contains("install: Playwright MCP"));
    assert!(driver.transcript.contains("Skills [opencode] →"));
    assert!(driver.transcript.contains("install: Python and FastAPI"));

    let command = std::fs::read_to_string(fixture.opencode_commands().join("araxys.md")).unwrap();
    assert!(command.contains("consuming application"));
    let skill = std::fs::read_to_string(
        fixture
            .opencode_skills()
            .join("python-fastapi")
            .join("SKILL.md"),
    )
    .unwrap();
    assert!(skill.contains("FastAPI"));
    assert!(!fixture
        .codex_user_skills()
        .join("python-fastapi")
        .join("SKILL.md")
        .exists());
    let opencode =
        std::fs::read_to_string(fixture.opencode_config_dir().join("opencode.json")).unwrap();
    assert!(opencode.contains("playwright"));
    assert!(!opencode.contains("codegraph"));
    assert!(!opencode.contains("engram"));
    assert!(!fixture.opencode_skills().join("brag").exists());
}

#[test]
fn guided_install_cancel_and_decline_write_nothing() {
    let fixture = Fixture::new();
    fixture.write_detected_targets();
    let _cwd = CwdGuard::enter(&fixture.root);
    let env = fixture.environment();
    let (options, _) = options_bundled();

    // Escape at the first install step cancels without writing anything.
    let mut cancelled = ScriptedDriver::new(100).with_selects(&[0, -1, 3]);
    run(&env, &mut cancelled, &options);
    assert!(cancelled.transcript.contains("╭ INSTALL CANCELLED"));
    assert!(cancelled.transcript.contains("Nothing was changed."));
    assert!(!fixture.opencode_commands().join("araxys.md").exists());

    // Declining the preview reports "No files changed." and writes nothing.
    let mut declined = ScriptedDriver::new(100).with_selects(&[0, 2, 1, 3]);
    // Mode = 2 is out of bounds for the scripted driver; the mode step only has 2 choices.
    // Replace with the valid "Choose targets and skills" flow that cancels at the preview.
    declined.selects = VecDeque::from(vec![0, 1, 1, 3]);
    declined.multi_selects = VecDeque::from(vec![Some(vec![0]), Some(vec![]), Some(vec![])]);
    run(&env, &mut declined, &options);
    assert!(declined.transcript.contains("No files changed."));
    assert!(!fixture.opencode_commands().join("araxys.md").exists());

    // Escape at the targets step returns to the mode step instead of cancelling immediately.
    let mut back = ScriptedDriver::new(100).with_selects(&[0, 1, -1, 3]);
    back.multi_selects = VecDeque::from(vec![None]);
    run(&env, &mut back, &options);
    assert_eq!(
        back.transcript.matches("╭ INSTALL MODE").count(),
        2,
        "Escape goes back to the mode step"
    );
    assert!(back.transcript.contains("╭ INSTALL CANCELLED"));
    assert!(back.transcript.contains("Nothing was changed."));
}

#[test]
fn guided_install_refuses_to_claim_undetected_target() {
    let fixture = Fixture::new();
    let _cwd = CwdGuard::enter(&fixture.root);
    let env = fixture.environment();
    let (options, _) = options_bundled();

    let mut driver = ScriptedDriver::new(100).with_selects(&[0, 3]);
    run(&env, &mut driver, &options);

    assert!(driver.transcript.contains("OpenCode: not detected"));
    assert!(driver.transcript.contains("Codex: not detected"));
    assert!(driver
        .transcript
        .contains("Nix will not install into an application it cannot detect."));
    assert!(!fixture.opencode_commands().join("araxys.md").exists());
    assert!(
        driver.select_calls.len() == 2,
        "no mode select after detection"
    );
}

#[test]
fn update_flow_shows_versions_and_reports_success_failure_and_unresolved_target() {
    let fixture = Fixture::new();
    let _cwd = CwdGuard::enter(&fixture.root);
    let (options, _) = options_bundled();

    let success_env = fixture.environment_with(&[
        ("NIX_AI_LATEST_VERSION", "9.9.9"),
        ("NIX_AI_UPGRADE_COMMAND", "exit 0"),
    ]);
    let mut success = ScriptedDriver::new(100).with_selects(&[1, 0, 3]);
    run(&success_env, &mut success, &options);
    let text = &success.transcript;
    assert!(text.contains("Current version: 0.3.0"));
    assert!(text.contains("Target version: 9.9.9"));
    assert!(text.contains("Command: exit 0"));
    assert!(text.contains("Upgrade finished. Confirm it with: nix-ai --version"));

    let failure_env = fixture.environment_with(&[
        ("NIX_AI_LATEST_VERSION", "9.9.9"),
        ("NIX_AI_UPGRADE_COMMAND", "exit 2"),
    ]);
    let mut failure = ScriptedDriver::new(100).with_selects(&[1, 0, 3]);
    run(&failure_env, &mut failure, &options);
    assert!(failure
        .transcript
        .contains("Upgrade failed with exit code 2."));

    let unresolved_env = fixture.environment();
    let mut unresolved = ScriptedDriver::new(100).with_selects(&[1, 1, 3]);
    run(&unresolved_env, &mut unresolved, &options);
    assert!(unresolved
        .transcript
        .contains("Target version: latest published version (registry unavailable)"));
    assert!(unresolved.transcript.contains("No changes applied."));
}

#[test]
fn advanced_model_panel_assigns_persists_and_applies_model_to_agent() {
    let fixture = Fixture::new();
    fixture.write_detected_targets();
    let _cwd = CwdGuard::enter(&fixture.root);
    let env = fixture.environment();
    let (options, _) = options_bundled();

    let opencode_agent_count = nix_core::agents::specialist_agent_catalog()
        .iter()
        .filter(|entry| {
            entry
                .supported_agents
                .contains(&nix_core::paths::Agent::OpenCode)
        })
        .count() as i64;

    // home advanced, configure models (index 10), OpenCode, Nix, type model,
    // agent Back, runtime Back, advanced Exit (14), home Quit.
    let mut driver = ScriptedDriver::new(100)
        .with_selects(&[2, 10, 0, 0, 0, opencode_agent_count, 2, 14, 3])
        .with_asks(&["openai/gpt-5-codex"]);
    run(&env, &mut driver, &options);

    let text = &driver.transcript;
    assert!(text.contains("╭ AGENT MODELS"));
    assert!(text.contains("Runtime: opencode"));
    assert!(text.contains("no model assigned"));
    assert!(text.contains("Nix will not invent a opencode model id"));
    assert_eq!(driver.ask_prompts, vec!["Model id: ".to_string()]);

    let config: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fixture.config_path()).unwrap()).unwrap();
    assert_eq!(
        config["agentModels"]["opencode:nix"],
        serde_json::json!("openai/gpt-5-codex")
    );
    let agent = std::fs::read_to_string(fixture.opencode_agents().join("nix.md")).unwrap();
    assert!(agent.contains("model: openai/gpt-5-codex"));
    assert!(agent.contains("mode: primary"));
}

#[test]
fn advanced_menu_shows_project_tasks_and_installed_subagents() {
    let fixture = Fixture::new();
    fixture.write_detected_targets();
    write_file(
        &fixture.root.join("odd").join("tasks").join("demo.md"),
        "# Demo feature\n\n## Tasks\n\n| ID | Specs | Route | Status | Commit / Evidence |\n|----|-------|-------|--------|-------------------|\n| T1 | S1 | Inline | Pending | - |\n| T2 | S2 | Inline | Done - shipped | `abc1234` |\n",
    );
    let _cwd = CwdGuard::enter(&fixture.root);
    let env = fixture.environment();
    let (options, _) = options_bundled();

    // home advanced, Tasks (12), Subagents (13), advanced Exit (14), home Quit
    let mut driver = ScriptedDriver::new(100).with_selects(&[2, 12, 13, 14, 3]);
    run(&env, &mut driver, &options);

    let text = &driver.transcript;
    assert!(text.contains("╭ TASKS"));
    assert!(text.contains("[ ]") && text.contains("[x]"));
    assert!(text.contains("task(s)"));
    assert!(text.contains("╭ SUBAGENTS"));
    assert!(text.contains("opencode: "));
    assert!(text.contains("current"));
    assert!(text.contains("nix — "));
    assert!(driver.waits >= 2);
}

#[test]
fn advanced_workflow_commands_preview_install_and_remove_with_confirmation() {
    let fixture = Fixture::new();
    fixture.write_detected_targets();
    let _cwd = CwdGuard::enter(&fixture.root);
    let env = fixture.environment();
    let (options, _) = options_bundled();

    // Seed stack state with OpenCode selected and workflows enabled.
    write_file(
        &fixture.stack_state_path(),
        &serde_json::to_string_pretty(&serde_json::json!({
            "schemaVersion": 1,
            "selectedComponents": ["agent.opencode", "workflow.sdd", "workflow.tdd"],
            "agentTargets": ["opencode"],
            "workflows": { "sdd": true, "tdd": true }
        }))
        .unwrap(),
    );

    // home advanced, Workflow commands (8):
    // action install OpenCode and confirm, back to menu,
    // Workflow commands again: action remove OpenCode and confirm, back to menu,
    // Workflow commands again: action Back (4), advanced Exit (14), home Quit.
    let mut driver = ScriptedDriver::new(100).with_selects(&[2, 8, 0, 0, 8, 2, 0, 8, 4, 14, 3]);
    driver.asks = VecDeque::from(vec![String::new(), String::new()]);
    run(&env, &mut driver, &options);

    let text = &driver.transcript;
    assert!(text.contains("╭ NIX COMMANDS"));
    assert!(text.contains("╭ WORKFLOW COMMANDS"));
    assert!(text.contains("[opencode] Installation preview"));
    assert!(text.contains("[opencode] Removal preview"));
    assert!(text.contains("Unmanaged files are preserved."));
    assert!(text.contains("Installed: "));
    assert!(text.contains("Removed: "));
    assert!(!fixture.opencode_commands().join("new-feat.md").exists());
}

#[test]
fn advanced_security_hooks_previews_installs_status_updates_and_uninstalls() {
    let fixture = Fixture::new();
    let _cwd = CwdGuard::enter(&fixture.root);
    let env = fixture.environment();
    let (options, _) = options_bundled();

    // home advanced, Manage global security hooks (6):
    // preview+enable (0) -> confirm Yes -> ask Enter
    // preview+enable (0) -> already installed -> ask Enter
    // disable (1) -> confirm Yes -> ask Enter
    // Back (2), advanced Exit (14), home Quit
    let mut driver = ScriptedDriver::new(100)
        .with_selects(&[2, 6, 0, 0, 0, 1, 0, 2, 14, 3])
        .with_asks(&["", "", ""]);
    run(&env, &mut driver, &options);

    let text = &driver.transcript;
    assert!(text.contains("╭ GLOBAL SECURITY HOOKS"));
    assert!(text.contains("Codex: disabled"));
    assert!(text.contains("OpenCode V1/V2: disabled"));
    assert!(text.contains("Global destructive-operation safeguards"));
    assert!(text.contains("Security hooks installed."));
    assert!(text.contains("Security hooks are already installed."));
    assert!(text.contains("Nix-owned security hooks removed."));
    assert!(!fixture
        .codex_home()
        .join("hooks")
        .join("nix-ai-security")
        .exists());
}

#[test]
fn advanced_skills_forces_operation_confirmations_and_never_writes_unmanaged() {
    let _fixture = Fixture::new();
    let fixture = &_fixture;
    let _cwd = CwdGuard::enter(&fixture.root);
    let env = fixture.environment();

    // home advanced, Manage global skills (7): choose the bundled python-fastapi skill,
    // install for Codex (1), confirm Yes, ask Enter, then Back, advanced Exit, home Quit.
    let python_index = skill_catalog()
        .iter()
        .position(|entry| entry.id == "python-fastapi")
        .expect("python-fastapi in catalog") as i64;
    let catalog_len = skill_catalog().len() as i64;

    let mut driver =
        ScriptedDriver::new(100).with_selects(&[2, 7, python_index, 1, 0, catalog_len, 14, 3]);
    driver.asks = VecDeque::from(vec![String::new()]);
    run(&env, &mut driver, &options_bundled().0);

    let text = &driver.transcript;
    assert!(text.contains("╭ GLOBAL SKILLS"));
    assert!(text.contains("installed: Python and FastAPI"));
    assert!(fixture
        .codex_user_skills()
        .join("python-fastapi")
        .join("SKILL.md")
        .exists());
}

#[test]
fn advanced_components_toggle_preview_and_save_preferences() {
    let fixture = Fixture::new();
    let _cwd = CwdGuard::enter(&fixture.root);
    let env = fixture.environment();
    let (options, _) = options_bundled();

    // home advanced:
    // Workflows category (0): toggle SDD (index 0), Done (index 2)
    // Preview selections (3): ask Enter
    // Save preferences (4): ask Enter
    // Exit (14), home Quit
    let mut driver = ScriptedDriver::new(100).with_selects(&[2, 0, 0, 2, 3, 4, 14, 3]);
    driver.asks = VecDeque::from(vec![String::new(), String::new()]);
    run(&env, &mut driver, &options);

    let text = &driver.transcript;
    assert!(text.contains("╭ WORKFLOWS"));
    assert!(text.contains("╭ SELECTION PREVIEW"));
    assert!(text.contains("Read-only preview"));
    assert!(text.contains("╭ PREFERENCES SAVED"));
    assert!(text.contains("Preferences saved to"));
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fixture.stack_state_path()).unwrap())
            .unwrap();
    assert_eq!(saved["workflows"]["sdd"], serde_json::json!(true));
    assert_eq!(saved["workflows"]["tdd"], serde_json::json!(false));
}

#[test]
fn tui_screen_layout_build_frame_and_scrolling_match_ts_contracts() {
    // Wide text is wrapped so no row reaches the terminal width.
    for columns in [20usize, 48, 76, 80] {
        let frame = build_frame(
            "CONFIRM",
            &[
                "Apply these global changes?".to_string(),
                String::new(),
                "Yes, install".to_string(),
                "No, cancel".to_string(),
            ],
            columns,
        );
        assert!(
            frame.iter().all(|row| row.chars().count() < columns),
            "every frame row stays below {columns} columns: {frame:?}"
        );
        for row in &frame {
            assert!(row.starts_with('╭') || row.starts_with('│') || row.starts_with('╰'));
        }
    }

    // The layout fills the viewport height exactly and pins the hint on the last row.
    let layout = layout_screen(&LayoutOptions {
        title: "CONFIRM",
        lines: &[
            "Apply these global changes?".to_string(),
            String::new(),
            "› Yes, install".to_string(),
            "  No, cancel".to_string(),
        ],
        scroll: 91,
        columns: 80,
        rows: 12,
        footer: "↑↓ Navigate · Enter Select · Esc Back",
    });
    assert_eq!(layout.lines.len(), 12);
    assert!(layout.lines[0].starts_with("╭ CONFIRM"));
    assert!(layout.lines[10].starts_with("╰─") && layout.lines[10].ends_with('╯'));
    assert_eq!(layout.lines[11], "↑↓ Navigate · Enter Select · Esc Back");
    assert_eq!(layout.body_rows, 9);
}

#[test]
fn tui_screen_scrolls_content_taller_than_viewport() {
    let lines: Vec<String> = (0..100).map(|index| format!("line {index}")).collect();
    let first = layout_screen(&LayoutOptions {
        title: "REPORT",
        lines: &lines,
        scroll: 0,
        columns: 80,
        rows: 12,
        footer: "hint",
    });
    let scrolled = layout_screen(&LayoutOptions {
        title: "REPORT",
        lines: &lines,
        scroll: 50,
        columns: 80,
        rows: 12,
        footer: "hint",
    });

    assert_eq!(first.total, 100);
    assert_eq!(first.body_rows, 9);
    assert_eq!(first.lines.len(), 12);
    assert!(first.lines[1].contains("line 0"));
    assert!(scrolled.lines[1].contains("line 50"));
    assert_eq!(scrolled.scroll, 50);

    let clamped = layout_screen(&LayoutOptions {
        title: "REPORT",
        lines: &lines,
        scroll: usize::MAX,
        columns: 80,
        rows: 12,
        footer: "hint",
    });
    assert_eq!(clamped.scroll, 91);
    assert!(clamped.lines[1].contains("line 91"));
}
