use ccometixline::cli::Cli;
use ccometixline::config::{Config, InputData, SegmentId};
use ccometixline::core::{collect_all_segments, StatusLineGenerator};
use ccometixline::ui::{MainMenu, MenuResult};
use std::io::{self, IsTerminal};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse_args();

    if cli.config {
        ccometixline::ui::run_configurator()?;
        return Ok(());
    }

    if cli.install_font {
        if let Err(err) = ccometixline::utils::font_installer::install() {
            eprintln!("❌ {}", err);
            std::process::exit(1);
        }
        return Ok(());
    }

    // Load configuration
    let mut config = Config::load().unwrap_or_else(|_| Config::default());

    // Apply theme override if provided
    if let Some(theme) = cli.theme {
        config = ccometixline::ui::themes::ThemePresets::get_theme(&theme);
    }

    if cli.codexbar {
        for segment in &mut config.segments {
            if segment.id == SegmentId::Usage {
                segment.options.insert("codexbar_sync".into(), true.into());
            }
        }
    }

    // Check if stdin has data
    if io::stdin().is_terminal() {
        if let Some(result) = MainMenu::run()? {
            match result {
                MenuResult::LaunchConfigurator => {
                    ccometixline::ui::run_configurator()?;
                }
                MenuResult::InitConfig | MenuResult::CheckConfig => {}
                MenuResult::Exit => {}
            }
        }
        return Ok(());
    }

    // Read Claude Code data from stdin
    let stdin = io::stdin();
    let input: InputData = serde_json::from_reader(stdin.lock())?;

    // Collect segment data
    let segments_data = collect_all_segments(&config, &input);

    // Render statusline (auto-wraps onto multiple lines when terminal narrows)
    let generator = StatusLineGenerator::new(config);
    let budget = StatusLineGenerator::terminal_width_budget();
    let statusline = generator.generate_with_width(segments_data, budget);

    println!("{}", statusline);

    Ok(())
}
