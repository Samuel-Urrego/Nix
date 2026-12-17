use std::io::{self, IsTerminal, Write};
use std::path::Path;

use nix_core::error::{NixError, Result};
use nix_core::paths::{shorten_path, Environment};
use nix_core::system::{
    create_upgrade_plan, project_metadata, resolve_latest_version, run_configured_upgrade,
};

use crate::tui_keyboard::{
    multi_select_with_keyboard, select_with_keyboard, view_with_keyboard, wait_for_keyboard,
    Progress, ProgressReporter,
};
use crate::tui_screen::{layout_screen, write_frame, LayoutOptions, Screen};

pub(crate) const WOLF: &str = include_str!("../assets/wolf.txt");
pub(crate) const WELCOME_SUBTITLE: &str = "  Global installer and updater for Codex and OpenCode";

pub trait TuiDriver {
    fn columns(&self) -> usize;
    fn frame(&mut self, title: &str, lines: &[String]);
    fn ask(&mut self, prompt: &str) -> Result<String>;
    fn select(
        &mut self,
        prompt: &str,
        choices: &[String],
        title: &str,
        banner: Option<&[String]>,
        initial_index: Option<i64>,
    ) -> Result<i64>;
    fn multi_select(
        &mut self,
        prompt: &str,
        choices: &[String],
        title: &str,
        initial_selected: &[usize],
    ) -> Result<Option<Vec<usize>>>;
    fn view(&mut self, title: &str, lines: &[String], footer: Option<&str>) -> Result<()>;
    fn wait(&mut self) -> Result<()>;
    fn progress(&mut self, title: &str, total: usize) -> Box<dyn ProgressReporter + '_>;
    fn report(&mut self, title: &str, lines: &[String]) -> Result<()>;
    fn clear(&mut self) -> Result<()>;
    fn close(&mut self);

    /// Yes/No selection. Defaults to No so an accidental Enter changes nothing.
    fn confirm(&mut self, prompt: &str, yes_label: &str, no_label: &str) -> Result<bool> {
        let choices = vec![yes_label.to_string(), no_label.to_string()];
        let selected = self.select(prompt, &choices, "CONFIRM", None, Some(1))?;
        Ok(selected == 0)
    }
}

pub struct InteractiveDriver {
    screen: Screen,
}

impl Default for InteractiveDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl InteractiveDriver {
    pub fn new() -> Self {
        Self {
            screen: Screen::new(),
        }
    }

    fn ensure_screen(&mut self) {
        if !self.screen.is_open() {
            self.screen.open();
        }
    }
}

impl TuiDriver for InteractiveDriver {
    fn columns(&self) -> usize {
        self.screen.columns()
    }

    fn frame(&mut self, title: &str, lines: &[String]) {
        write_frame(title, lines, self.screen.columns());
    }

    fn ask(&mut self, prompt: &str) -> Result<String> {
        print!("{prompt}");
        io::stdout().flush()?;
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
        Ok(line.trim_end_matches(['\r', '\n']).to_string())
    }

    fn select(
        &mut self,
        prompt: &str,
        choices: &[String],
        title: &str,
        banner: Option<&[String]>,
        initial_index: Option<i64>,
    ) -> Result<i64> {
        self.ensure_screen();
        select_with_keyboard(
            &mut self.screen,
            prompt,
            choices,
            title,
            banner,
            initial_index.unwrap_or(0),
        )
        .map_err(|error| NixError::new(error.to_string()))
    }

    fn multi_select(
        &mut self,
        prompt: &str,
        choices: &[String],
        title: &str,
        initial_selected: &[usize],
    ) -> Result<Option<Vec<usize>>> {
        self.ensure_screen();
        multi_select_with_keyboard(&mut self.screen, prompt, choices, title, initial_selected)
            .map_err(|error| NixError::new(error.to_string()))
    }

    fn view(&mut self, title: &str, lines: &[String], footer: Option<&str>) -> Result<()> {
        self.ensure_screen();
        view_with_keyboard(
            &mut self.screen,
            title,
            lines,
            footer.unwrap_or("↑↓ Scroll · PgUp/PgDn Page · Enter Continue · Esc Back"),
        )
        .map_err(|error| NixError::new(error.to_string()))
    }

    fn wait(&mut self) -> Result<()> {
        wait_for_keyboard();
        Ok(())
    }

    fn progress(&mut self, title: &str, total: usize) -> Box<dyn ProgressReporter + '_> {
        self.ensure_screen();
        Box::new(Progress::new(title, total, Some(&mut self.screen)))
    }

    fn report(&mut self, title: &str, lines: &[String]) -> Result<()> {
        self.ensure_screen();
        let layout = layout_screen(&LayoutOptions {
            title,
            lines,
            scroll: 0,
            columns: self.screen.columns(),
            rows: self.screen.rows(),
            footer: "Press Enter to continue",
        });
        self.screen.paint(&layout.lines);
        Ok(())
    }

    fn clear(&mut self) -> Result<()> {
        if !self.screen.is_open() {
            let mut stdout = io::stdout();
            let _ = write!(stdout, "\u{1b}[2J\u{1b}[H");
            let _ = stdout.flush();
        }
        Ok(())
    }

    fn close(&mut self) {
        self.screen.close();
    }
}

#[derive(Debug, Clone, Default)]
pub struct TuiRunOptions {
    pub skill_options: nix_core::skills::SkillInstallerOptions,
}

pub fn run_tui(env: &Environment) -> Result<i32> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        println!("{WOLF}");
        println!();
        println!("The nix-ai TUI requires an interactive terminal. Run `nix-ai` from Windows Terminal or PowerShell.");
        return Ok(1);
    }
    let mut driver = InteractiveDriver::new();
    run_tui_with(env, &mut driver, &TuiRunOptions::default())
}

pub fn run_tui_with(
    env: &Environment,
    driver: &mut dyn TuiDriver,
    options: &TuiRunOptions,
) -> Result<i32> {
    let state_path = env.stack_state_path();
    let result = (|| -> Result<i32> {
        let mut done = false;
        let mut first_home = true;
        while !done {
            if !first_home {
                driver.clear()?;
            }
            let banner = if first_home {
                welcome_banner(driver)
            } else {
                None
            };
            first_home = false;
            let home_choices = vec![
                "Install AI-STACK".to_string(),
                "Update AI-STACK".to_string(),
                "Advanced management".to_string(),
                "Quit".to_string(),
            ];
            let home_action = driver.select(
                "What would you like to do?",
                &home_choices,
                "NIX AI-STACK",
                banner.as_deref(),
                None,
            )?;
            if home_action == 3 || home_action < 0 {
                done = true;
                continue;
            }
            driver.clear()?;
            if home_action == 0 {
                crate::tui_install::run_guided_install(env, driver, &state_path, options)?;
                continue;
            }
            if home_action == 1 {
                run_update(env, driver)?;
                continue;
            }
            crate::tui_management::run_advanced_management(env, driver, &state_path)?;
        }
        Ok(0)
    })();
    driver.close();
    result
}

fn welcome_banner(driver: &dyn TuiDriver) -> Option<Vec<String>> {
    if driver.columns() < 34 {
        return None;
    }
    let mut lines: Vec<String> = WOLF.lines().map(str::to_string).collect();
    lines.push(String::new());
    lines.push(WELCOME_SUBTITLE.to_string());
    Some(lines)
}

pub(crate) fn shorten(env: &Environment, value: &Path) -> String {
    shorten_path(
        &value.to_string_lossy(),
        Some(env.home_directory().as_path()),
    )
}

pub(crate) fn pause(
    driver: &mut dyn TuiDriver,
    title: &str,
    lines: Vec<String>,
    footer: Option<&str>,
) -> Result<()> {
    driver.view(
        title,
        &lines,
        footer.or(Some("Press Enter to return to the home screen.")),
    )
}

fn run_update(env: &Environment, driver: &mut dyn TuiDriver) -> Result<()> {
    let metadata = project_metadata();
    let configured = env.get("NIX_AI_UPGRADE_COMMAND").map(str::to_string);
    let plan = create_upgrade_plan(configured.clone());
    let target = resolve_latest_version(env.get("NIX_AI_LATEST_VERSION").map(str::to_string));
    driver.clear()?;
    driver.frame(
        "AI-STACK UPDATE",
        &[
            format!("Current version: {}", metadata.version),
            format!(
                "Target version: {}",
                target
                    .as_deref()
                    .unwrap_or("latest published version (registry unavailable)")
            ),
            format!("Command: {}", plan.command_line),
        ],
    );
    if target.as_deref() == Some(metadata.version) {
        pause(
            driver,
            "AI-STACK UPDATE",
            vec![
                "The installed version is already the latest published version. Nothing to do."
                    .to_string(),
            ],
            None,
        )?;
        return Ok(());
    }
    let confirmed = driver.select(
        "Update the globally installed AI-STACK now?",
        &["Yes, update".to_string(), "No, cancel".to_string()],
        "CONFIRM",
        None,
        Some(1),
    )?;
    if confirmed != 0 {
        pause(
            driver,
            "AI-STACK UPDATE",
            vec!["No changes applied.".to_string()],
            None,
        )?;
        return Ok(());
    }
    driver.clear()?;
    driver.frame("AI-STACK UPDATE", &["Running the upgrade...".to_string()]);
    let outcome = run_configured_upgrade(&plan, configured.as_deref());
    if outcome.exit_code == 0 {
        pause(
            driver,
            "AI-STACK UPDATED",
            vec!["Upgrade finished. Confirm it with: nix-ai --version".to_string()],
            None,
        )?;
        return Ok(());
    }
    let mut lines = Vec::new();
    if let Some(failure) = &outcome.failure {
        lines.push(format!("Upgrade failed: {failure}"));
    }
    lines.push(format!(
        "Upgrade failed with exit code {}. Run the printed command manually to see the output.",
        outcome.exit_code
    ));
    pause(driver, "AI-STACK UPDATE FAILED", lines, None)
}
