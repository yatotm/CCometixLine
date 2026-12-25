use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = "ccline")]
#[command(version, about = "High-performance Claude Code StatusLine")]
pub struct Cli {
    /// Enter TUI configuration mode
    #[arg(short = 'c', long = "config")]
    pub config: bool,

    /// Set theme
    #[arg(short = 't', long = "theme")]
    pub theme: Option<String>,

    #[arg(
        long,
        help = "Read shared Claude quota from the local CodexBar snapshot"
    )]
    pub codexbar: bool,

    /// Install the bundled Nerd Font symbols for Windows Terminal (Windows only)
    #[arg(long = "install-font")]
    pub install_font: bool,
}

impl Cli {
    pub fn parse_args() -> Self {
        Self::parse()
    }
}
