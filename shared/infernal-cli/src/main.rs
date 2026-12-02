use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use infernal_convert::{convert_image_path, save_png, AsciiOptions};
use infernal_hub as hub;
use infernal_media::is_image;
use infernal_protocol::PlatformAsset;

#[derive(Parser)]
#[command(name = "infernal", version, about = "Herramientas de Infernal Studio")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Convierte una imagen a ASCII (PNG, TXT o HTML).
    Convert(ConvertArgs),
    /// Genera un logo ASCII a partir de una imagen.
    Logo(LogoArgs),
    /// Valida un catálogo JSON.
    Catalog {
        #[command(subcommand)]
        command: CatalogCommand,
    },
    /// Instala, lista, lanza y desinstala apps del hub.
    Hub {
        #[command(subcommand)]
        command: HubCommand,
    },
}

#[derive(clap::Args)]
struct ConvertArgs {
    input: PathBuf,
    #[arg(short, long)]
    out: Option<PathBuf>,
    #[arg(short, long, default_value_t = 100)]
    width: usize,
    #[arg(long, default_value = " .:-=+*#%@")]
    chars: String,
    #[arg(long)]
    invert: bool,
    #[arg(long, default_value_t = 8)]
    cell_w: u32,
    #[arg(long, default_value_t = 14)]
    cell_h: u32,
    /// png, txt o html. Si se omite, se deduce de la extensión de salida.
    #[arg(long)]
    format: Option<String>,
}

#[derive(clap::Args)]
struct LogoArgs {
    input: PathBuf,
    #[arg(short, long)]
    out: Option<PathBuf>,
    #[arg(short, long, default_value_t = 32)]
    width: usize,
    #[arg(long, default_value = " .:-=+*#%@")]
    chars: String,
    #[arg(long)]
    invert: bool,
}

#[derive(Subcommand)]
enum CatalogCommand {
    /// Comprueba que el catálogo cumple el contrato.
    Check { path: PathBuf },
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
    /// Lanza la versión instalada más reciente.
    Launch {
        #[arg(long)]
        root: PathBuf,
        id: String,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Convert(args) => convert(args, false),
        Command::Logo(args) => convert(
            ConvertArgs {
                input: args.input,
                out: args.out,
                width: args.width,
                chars: args.chars,
                invert: args.invert,
                cell_w: 8,
                cell_h: 14,
                format: Some("txt".into()),
            },
            true,
        ),
        Command::Catalog {
            command: CatalogCommand::Check { path },
        } => {
            let raw = std::fs::read_to_string(&path)
                .with_context(|| format!("no se pudo leer {}", path.display()))?;
            let catalog = infernal_protocol::Catalog::from_json(&raw)?;
            println!("[OK] catálogo válido: {} apps", catalog.apps.len());
            Ok(())
        }
        Command::Hub { command } => hub_command(command),
    }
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
    }
}

fn convert(args: ConvertArgs, logo: bool) -> Result<()> {
    if !args.input.exists() {
        bail!("no existe: {}", args.input.display());
    }
    if !is_image(&args.input) {
        bail!("por ahora convert acepta imágenes; el vídeo se integra en la fase de estudio");
    }

    let options = AsciiOptions {
        width: args.width,
        chars: args.chars,
        invert: args.invert,
        cell_w: args.cell_w,
        cell_h: args.cell_h,
        ..Default::default()
    };
    let frame = convert_image_path(&args.input, &options)?;
    let format = args.format.unwrap_or_else(|| infer_format(&args.out, logo));
    let out = args
        .out
        .unwrap_or_else(|| default_out(&args.input, &format, logo));

    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }

    match format.as_str() {
        "png" => save_png(&frame, &options, &out)?,
        "txt" => std::fs::write(&out, frame.text())?,
        "html" => std::fs::write(&out, frame.html())?,
        other => bail!("formato no soportado: {other} (usa png, txt o html)"),
    }

    println!(
        "[OK] {}x{} → {} ({})",
        frame.width,
        frame.height,
        out.display(),
        format
    );
    Ok(())
}

fn infer_format(out: &Option<PathBuf>, logo: bool) -> String {
    if logo {
        return "txt".into();
    }
    match out
        .as_ref()
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("txt") => "txt".into(),
        Some("html" | "htm") => "html".into(),
        _ => "png".into(),
    }
}

fn default_out(input: &Path, format: &str, logo: bool) -> PathBuf {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("ascii");
    let suffix = if logo { "-logo" } else { "-ascii" };
    input.with_file_name(format!("{stem}{suffix}.{format}"))
}
