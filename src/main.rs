use std::{
    io::{IsTerminal, Write},
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};

use avarx::{auth::Role, compare, config::Config, db, scan, state::App};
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
    /// Copy all data into one file, also while the server runs. An older file
    /// with that name is replaced.
    Backup { file: PathBuf },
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
    /// Read the structure of a project and send it to an Avarx. An AI gets the
    /// address for it from the tool `map_scan`.
    ///
    /// Only paths, names and links are sent. What files say about themselves is
    /// printed here, for the AI on this machine.
    Scan {
        #[arg(default_value = ".")]
        folder: PathBuf,
        /// Without an address, what would be sent is printed.
        #[arg(long, value_name = "ADDRESS")]
        to: Option<String>,
    },
    /// Say what a change touches, in Markdown: what is different between two
    /// folders with the same project, and what else uses it. Needs no server.
    Compare {
        /// The project as it was. An empty folder if it is new.
        before: PathBuf,
        /// The project as it is now.
        after: PathBuf,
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
    match command {
        Command::Serve => avarx::serve(Config::from_env()?).await.map_err(|error| error.to_string()),
        Command::Healthcheck => healthcheck(&Config::from_env()?).await,
        Command::Backup { file } => back_up(&Config::from_env()?, &file).await,
        Command::ResetPassword { username } => reset_password(Config::from_env()?, username).await,
        Command::AddPerson { username, role } => add_person(Config::from_env()?, &username, role).await,
        Command::Scan { folder, to } => send_scan(&folder, to.as_deref()).await,
        Command::Compare { before, after } => {
            let text = compare::compare(&before, &after)
                .map_err(|error| format!("this could not be compared, {error}"))?;
            println!("{text}");
            Ok(())
        }
    }
}

/// Programs show an AI about this much of what a command prints.
const MAX_HINTS: usize = 24_000;

async fn send_scan(folder: &std::path::Path, to: Option<&str>) -> Result<(), String> {
    let (outline, hints) = scan::scan(folder)
        .map_err(|error| format!("{} could not be read: {error}", folder.display()))?;
    let Some(to) = to else {
        println!("{}", serde_json::to_string(&outline).map_err(|error| error.to_string())?);
        return Ok(());
    };
    let response = reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|error| error.to_string())?
        .post(to)
        .json(&outline)
        .send()
        .await
        .map_err(|error| format!("Avarx could not be reached: {}", error.without_url()))?;
    let status = response.status();
    let answer = response.text().await.map_err(|error| error.without_url().to_string())?;
    if !status.is_success() {
        let error: serde_json::Value = serde_json::from_str(&answer).unwrap_or_default();
        let message = error["error"]["message"].as_str().unwrap_or("no reason given");
        return Err(format!("the scan was not accepted: {message}"));
    }
    let mut text = answer;
    if !hints.is_empty() {
        text.push_str("\nWhat files say about themselves. This was not sent.\n");
        let sent = text.len();
        for hint in &hints {
            if text.len() - sent > MAX_HINTS {
                text.push_str("The others begin with a comment as well.\n");
                break;
            }
            text.push_str(&format!("{}: {}\n", hint.path, hint.text));
        }
    }
    // Whoever reads this may stop halfway, as `head` does.
    let _ = std::io::stdout().write_all(text.as_bytes());
    Ok(())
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

async fn back_up(config: &Config, file: &std::path::Path) -> Result<(), String> {
    let database = config.database_path();
    let database = std::path::absolute(&database).unwrap_or(database);
    if !database.exists() {
        return Err(format!(
            "there is no database at {}; run this in the folder that Avarx is started in, or set \
             AVARX_DATA_DIR",
            database.display()
        ));
    }
    db::back_up(&database, file)
        .await
        .map_err(|error| format!("{} could not be backed up: {error}", database.display()))?;
    eprintln!("Everything in {} is now in {} too.", database.display(), file.display());
    Ok(())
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
