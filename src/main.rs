use std::{io::IsTerminal, process::ExitCode, time::Duration};

use avarx::{auth::Role, config::Config, state::App};
use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run the server (the default).
    Serve,
    /// Exit successfully if the local server is healthy. Used by Docker.
    Healthcheck,
    /// Set a new password, read from standard input, and sign out every device.
    ResetPassword {
        /// Whose password. Without a name, that of the first account.
        username: Option<String>,
    },
    /// Add somebody to the workspace, or change their role and password. The
    /// password is read from standard input.
    AddPerson {
        username: String,
        /// viewer, editor or owner.
        #[arg(long, default_value = "editor")]
        role: Role,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("avarx=info")),
        )
        .with_target(false)
        // Colour codes only get in the way in a log file.
        .with_ansi(std::io::stdout().is_terminal())
        .init();
    match run(Cli::parse().command.unwrap_or(Command::Serve)).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("avarx: {message}");
            ExitCode::FAILURE
        }
    }
}

async fn run(command: Command) -> Result<(), String> {
    let config = Config::from_env()?;
    match command {
        Command::Serve => avarx::serve(config).await.map_err(|error| error.to_string()),
        Command::Healthcheck => healthcheck(&config).await,
        Command::ResetPassword { username } => reset_password(config, username).await,
        Command::AddPerson { username, role } => add_person(config, &username, role).await,
    }
}

async fn healthcheck(config: &Config) -> Result<(), String> {
    let mut address = config.bind;
    if address.ip().is_unspecified() {
        address.set_ip(match address.ip() {
            std::net::IpAddr::V4(_) => std::net::Ipv4Addr::LOCALHOST.into(),
            std::net::IpAddr::V6(_) => std::net::Ipv6Addr::LOCALHOST.into(),
        });
    }
    let response = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|error| error.to_string())?
        .get(format!("http://{address}/healthz"))
        .send()
        .await
        .map_err(|error| error.without_url().to_string())?;
    if response.status().is_success() {
        Ok(())
    } else {
        Err(format!("the server answered {}", response.status()))
    }
}

fn read_password() -> Result<String, String> {
    eprintln!("Password (at least {} characters):", avarx::auth::MIN_PASSWORD);
    let mut password = String::new();
    std::io::stdin().read_line(&mut password).map_err(|error| error.to_string())?;
    Ok(password.trim_end_matches(['\r', '\n']).to_owned())
}

async fn reset_password(config: Config, username: Option<String>) -> Result<(), String> {
    let password = read_password()?;
    let app = App::new(config).await.map_err(|error| error.to_string())?;
    let username =
        app.accounts.reset(username.as_deref(), &password).await.map_err(|error| error.to_string())?;
    eprintln!("The password for {username} was changed and every device was signed out.");
    Ok(())
}

async fn add_person(config: Config, username: &str, role: Role) -> Result<(), String> {
    let password = read_password()?;
    let app = App::new(config).await.map_err(|error| error.to_string())?;
    app.accounts.add_person(username, &password, role).await.map_err(|error| error.to_string())?;
    eprintln!("{username} can sign in now, as {role}.");
    Ok(())
}
