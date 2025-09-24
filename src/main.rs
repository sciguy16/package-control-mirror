use clap::Parser;
use color_eyre::{eyre::eyre, Result};
use futures_util::TryStreamExt;
use indexmap::IndexMap;
use serde_json::Value;
use std::{io::Write, path::Path};

mod models;

use models::{Channel, Package};

const CHANNEL_URL: &str = "https://packagecontrol.io/channel_v3.json";
const CHANNEL_FILE: &str = "channel_v3.json";
const PATCHED_CHANNEL_FILE: &str = "channel_v3_patched.json";
const PACKAGES_FILE: &str = "cached-packages.json";
const CACHE_DIR: &str = "cache";

#[derive(Parser)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, clap::Subcommand)]
enum Command {
    #[clap(about = "Download the latest channel file from Package Control")]
    Update,
    #[clap(about = "Search the channel file for available packages")]
    Search { term: String },
    #[clap(about = "Select the named package for caching")]
    Select { pkg: String },
    #[clap(about = "Download any missing packages into the cache")]
    Download,
    #[clap(
        about = "Create a patched channel file with download URLs overwritten"
    )]
    Patch { base_url: String },
}

#[tokio::main]
async fn main() -> Result<()> {
    color_eyre::install()?;
    let args = Args::parse();

    let response = match args.command {
        Command::Update => update().await?,
        Command::Search { term } => search(term)?,
        Command::Select { pkg } => select(&pkg)?,
        Command::Download => download().await?,
        Command::Patch { base_url } => patch(&base_url)?,
    };
    println!("{response}");
    Ok(())
}

async fn update() -> Result<String> {
    do_download(CHANNEL_URL, Path::new(CHANNEL_FILE)).await?;

    Ok(String::new())
}

fn search(mut term: String) -> Result<String> {
    term.make_ascii_lowercase();

    let channel = read_channel_file()?;
    let result = channel
        .packages_cache
        .values()
        .flatten()
        .filter(|pkg| pkg.name.to_ascii_lowercase().contains(&term))
        .collect::<Vec<_>>();

    Ok(serde_json::to_string_pretty(&result)?)
}

fn select(pkg_name: &str) -> Result<String> {
    let mut cache = read_packages_file()?;
    let channel = read_channel_file()?;

    let mut values = channel
        .packages_cache
        .into_values()
        .flatten()
        .filter(|pkg| pkg.name == pkg_name);

    let found = values.next().expect("No result found");
    assert!(
        values.next().is_none(),
        "Multiple packages found matching name",
    );
    cache.insert(pkg_name.into(), found);

    write_packages_file(&cache)?;
    Ok(String::new())
}

async fn download() -> Result<String> {
    // For each package, check whether it's downloaded and then download
    // it if required

    let cache_dir = Path::new(CACHE_DIR);
    if !cache_dir.exists() {
        std::fs::create_dir_all(cache_dir)?;
    }

    let cache = read_packages_file()?;
    let mut count_downloaded = 0;
    for pkg in cache.values() {
        let filename = make_file_name(pkg)?;
        let path = cache_dir.join(filename);
        if !path.exists() {
            println!("Need to download {}", pkg.name);
            do_download(&pkg.releases.first().unwrap().url, &path).await?;
            count_downloaded += 1;
        }
    }

    Ok(format!("Downloaded {count_downloaded} packages"))
}

fn patch(base_url: &str) -> Result<String> {
    let json = std::fs::read_to_string(CHANNEL_FILE)?;

    let mut channel = serde_json::from_str::<Value>(&json)?;

    let mut release_count = 0;
    for pkg in channel["packages_cache"]
        .as_object_mut()
        .unwrap()
        .values_mut()
        .flat_map(|a| a.as_array_mut().unwrap())
    {
        let name = pkg["name"].as_str().unwrap().to_string();

        for release in pkg["releases"].as_array_mut().unwrap() {
            release["url"] = format!(
                "{}{}/{}-{}.zip",
                base_url,
                CACHE_DIR,
                name,
                release["version"].as_str().unwrap(),
            )
            .into();
            release_count += 1;
        }
    }

    let json = serde_json::to_string_pretty(&channel)?;
    std::fs::write(PATCHED_CHANNEL_FILE, json)?;

    Ok(format!("Patched {release_count} releases"))
}

fn read_channel_file() -> Result<Channel> {
    let json = std::fs::read_to_string(CHANNEL_FILE)?;
    serde_json::from_str(&json).map_err(Into::into)
}

fn read_packages_file() -> Result<IndexMap<String, Package>> {
    if !Path::new(PACKAGES_FILE).exists() {
        std::fs::write(PACKAGES_FILE, "{}")?;
    }
    let json = std::fs::read_to_string(PACKAGES_FILE)?;
    serde_json::from_str(&json).map_err(Into::into)
}

fn write_packages_file(cache: &IndexMap<String, Package>) -> Result<()> {
    let json = serde_json::to_string_pretty(cache)?;
    std::fs::write(PACKAGES_FILE, json).map_err(Into::into)
}

fn make_file_name(pkg: &Package) -> Result<String> {
    let latest = pkg
        .releases
        .first()
        .ok_or_else(|| eyre!("Package `{}` has no releases", pkg.name))?;
    Ok(format!("{}-{}", pkg.name, latest.version))
}

async fn do_download(url: &str, path: &Path) -> Result<()> {
    let mut out_file = std::fs::File::create(path)?;
    let mut stream = reqwest::get(url).await?.bytes_stream();
    while let Some(chunk) = stream.try_next().await? {
        out_file.write_all(&chunk)?;
    }

    Ok(())
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_search() {
        let out = search("vhdl".into()).unwrap();
        dbg!(&out);
        insta::assert_snapshot!(out);
    }
}
