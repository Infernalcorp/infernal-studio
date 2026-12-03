use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use infernal_hub as hub;
use infernal_protocol::{AppManifest, Catalog, PlatformAsset, APP_SCHEMA, CATALOG_SCHEMA};

#[derive(Parser)]
#[command(name = "infernal", version, about = "Herramientas de Infernal Studio")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
#[allow(clippy::large_enum_variant)]
enum Command {
    /// Valida y administra el catálogo JSON.
    Catalog {
        #[command(subcommand)]
        command: CatalogCommand,
    },
    /// Instala, lista, lanza, desinstala y hace rollback de apps del hub.
    Hub {
        #[command(subcommand)]
        command: HubCommand,
    },
}

#[derive(Subcommand)]
#[allow(clippy::large_enum_variant)]
enum CatalogCommand {
    /// Comprueba que el catálogo cumple el contrato.
    Check { path: PathBuf },
    /// Añade o actualiza una app a partir de un ZIP local.
    Add(AddArgs),
}

#[derive(clap::Args)]
struct AddArgs {
    /// Catálogo a modificar. Se crea si no existe.
    #[arg(long, default_value = "catalog/catalog.json")]
    catalog: PathBuf,
    #[arg(long)]
    id: String,
    #[arg(long)]
    name: String,
    #[arg(long)]
    version: String,
    #[arg(long)]
    description: String,
    #[arg(long, default_value = "")]
    subtitle: String,
    #[arg(long)]
    repo: String,
    #[arg(long)]
    entrypoint: String,
    /// ZIP local del que se calculan SHA-256 y tamaño.
    #[arg(long)]
    zip: PathBuf,
    /// URL pública del ZIP (GitHub Releases).
    #[arg(long)]
    url: String,
    #[arg(long, default_value = "windows-x86_64")]
    platform: String,
    #[arg(long, default_value = "0.1.0")]
    min_launcher: String,
    #[arg(long, default_value = "stable")]
    channel: String,
    /// Archivo de texto con el logo ASCII. Si se omite se usa un logo genérico.
    #[arg(long)]
    logo_file: Option<PathBuf>,
    #[arg(long, default_value = "")]
    changelog: String,
}

#[derive(Subcommand)]
enum HubCommand {
    /// Lista las apps instaladas y sus versiones.
    List {
        #[arg(long)]
        root: PathBuf,
    },
    /// Instala una app desde un ZIP local validando el manifiesto.
    Install {
        #[arg(long)]
        catalog: PathBuf,
        #[arg(long)]
        id: String,
        #[arg(long)]
        zip: PathBuf,
        #[arg(long)]
        root: PathBuf,
    },
    /// Descarga un asset y verifica su SHA-256.
    Download {
        #[arg(long)]
        url: String,
        #[arg(long)]
        sha256: String,
        #[arg(long, default_value_t = 0)]
        size: u64,
        #[arg(long)]
        out: PathBuf,
    },
    /// Desinstala una app completa o una versión concreta.
    Uninstall {
        #[arg(long)]
        root: PathBuf,
        id: String,
        #[arg(long)]
        version: Option<String>,
    },
    /// Lanza la versión activa.
    Launch {
        #[arg(long)]
        root: PathBuf,
        id: String,
    },
    /// Cambia la versión activa (rollback).
    Rollback {
        #[arg(long)]
        root: PathBuf,
        id: String,
        version: String,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Catalog { command } => catalog_command(command),
        Command::Hub { command } => hub_command(command),
    }
}

fn catalog_command(command: CatalogCommand) -> Result<()> {
    match command {
        CatalogCommand::Check { path } => {
            let raw = std::fs::read_to_string(&path)
                .with_context(|| format!("no se pudo leer {}", path.display()))?;
            let catalog = Catalog::from_json(&raw)?;
            println!("[OK] catálogo válido: {} apps", catalog.apps.len());
            Ok(())
        }
        CatalogCommand::Add(args) => add_app(args),
    }
}

fn add_app(args: AddArgs) -> Result<()> {
    if !args.zip.is_file() {
        bail!("no existe el ZIP: {}", args.zip.display());
    }
    let sha256 = hub::sha256_file(&args.zip)?;
    let size = std::fs::metadata(&args.zip)?.len();
    let logo_ascii = match args.logo_file.as_ref() {
        Some(path) => std::fs::read_to_string(path)
            .with_context(|| format!("no se pudo leer {}", path.display()))?,
        None => "   .---.\n  /     \\\n |  [ ]  |\n  \\     /\n   '---'".to_string(),
    };

    let mut catalog = if args.catalog.exists() {
        let raw = std::fs::read_to_string(&args.catalog)
            .with_context(|| format!("no se pudo leer {}", args.catalog.display()))?;
        Catalog::from_json(&raw)?
    } else {
        Catalog {
            schema: CATALOG_SCHEMA,
            generated_at: unix_timestamp(),
            apps: Vec::new(),
        }
    };

    let mut platforms = std::collections::BTreeMap::new();
    platforms.insert(
        args.platform.clone(),
        PlatformAsset {
            url: args.url.clone(),
            sha256,
            size,
        },
    );
    let manifest = AppManifest {
        schema: APP_SCHEMA,
        id: args.id.clone(),
        name: args.name.clone(),
        version: args.version.clone(),
        channel: args.channel.clone(),
        min_launcher: args.min_launcher.clone(),
        description: args.description.clone(),
        subtitle: args.subtitle.clone(),
        repo: args.repo.clone(),
        logo_ascii,
        entrypoint: args.entrypoint.clone(),
        platforms,
        published_at: unix_timestamp(),
        changelog: args.changelog.clone(),
    };
    manifest.validate()?;

    if let Some(existing) = catalog.apps.iter_mut().find(|app| app.id == manifest.id) {
        *existing = manifest;
    } else {
        catalog.apps.push(manifest);
    }
    catalog.apps.sort_by(|a, b| a.name.cmp(&b.name));
    catalog.generated_at = unix_timestamp();
    catalog.validate()?;

    if let Some(parent) = args.catalog.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut json = serde_json::to_string_pretty(&catalog)?;
    json.push('\n');
    std::fs::write(&args.catalog, json)?;
    println!(
        "[OK] {} v{} añadida a {} ({size} bytes)",
        args.id,
        args.version,
        args.catalog.display()
    );
    Ok(())
}

fn hub_command(command: HubCommand) -> Result<()> {
    match command {
        HubCommand::List { root } => {
            let apps = hub::scan_installed(&root)?;
            if apps.is_empty() {
                println!("[..] no hay apps instaladas en {}", root.display());
            }
            for app in apps {
                println!("{}  v{}  {}", app.id, app.version, app.path.display());
            }
            Ok(())
        }
        HubCommand::Install {
            catalog,
            id,
            zip,
            root,
        } => {
            let catalog = hub::load_catalog(catalog)?;
            let manifest = catalog
                .apps
                .iter()
                .find(|app| app.id == id)
                .with_context(|| format!("no existe la app {id} en el catálogo"))?;
            let installed = hub::install_from_zip(&zip, &root, manifest)?;
            println!(
                "[OK] {} v{} instalada en {}",
                installed.id,
                installed.version,
                installed.path.display()
            );
            Ok(())
        }
        HubCommand::Download {
            url,
            sha256,
            size,
            out,
        } => {
            let asset = PlatformAsset { url, sha256, size };
            hub::download_asset(&asset, &out)?;
            println!("[OK] descarga verificada: {}", out.display());
            Ok(())
        }
        HubCommand::Uninstall { root, id, version } => {
            if hub::uninstall(&root, &id, version.as_deref())? {
                println!("[OK] {id} desinstalada");
            } else {
                println!("[..] {id} no estaba instalada");
            }
            Ok(())
        }
        HubCommand::Launch { root, id } => {
            let app = hub::scan_installed(&root)?
                .into_iter()
                .find(|app| app.id == id)
                .with_context(|| format!("no hay instalación de {id} en {}", root.display()))?;
            let child = hub::launch(&app)?;
            println!(
                "[OK] {} v{} lanzada (pid {})",
                app.id,
                app.version,
                child.id()
            );
            Ok(())
        }
        HubCommand::Rollback { root, id, version } => {
            hub::set_active_version(&root, &id, &version)?;
            println!("[OK] {id} activa en v{version}");
            Ok(())
        }
    }
}

fn unix_timestamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    format!("{seconds}")
}
