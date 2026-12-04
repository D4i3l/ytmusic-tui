use super::banner::BANNER;
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::{
  fs,
  io::{stdin, Write},
  path::{Path, PathBuf},
};

const FILE_NAME: &str = "client.yml";
const CONFIG_DIR: &str = ".config";
const APP_CONFIG_DIR: &str = "ytmusic-tui";

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClientConfig {
  /// Raw browser cookie header. Anonymous access works without it, but the
  /// library, likes and history require a logged-in session.
  #[serde(default)]
  pub cookie: Option<String>,
  /// Interface language, e.g. `en`.
  #[serde(default = "default_lang")]
  pub lang: String,
  /// Region used for search results, e.g. `US`.
  #[serde(default = "default_region")]
  pub region: String,
}

fn default_lang() -> String {
  "en".to_string()
}

fn default_region() -> String {
  "US".to_string()
}

pub struct ConfigPaths {
  pub config_file_path: PathBuf,
}

impl ClientConfig {
  pub fn new() -> ClientConfig {
    ClientConfig {
      cookie: None,
      lang: default_lang(),
      region: default_region(),
    }
  }

  pub fn get_or_build_paths(&self) -> Result<ConfigPaths> {
    match dirs::home_dir() {
      Some(home) => {
        let path = Path::new(&home);
        let home_config_dir = path.join(CONFIG_DIR);
        let app_config_dir = home_config_dir.join(APP_CONFIG_DIR);

        if !home_config_dir.exists() {
          fs::create_dir(&home_config_dir)?;
        }

        if !app_config_dir.exists() {
          fs::create_dir(&app_config_dir)?;
        }

        let config_file_path = app_config_dir.join(FILE_NAME);

        Ok(ConfigPaths { config_file_path })
      }
      None => Err(anyhow!("No $HOME directory found for client config")),
    }
  }

  pub fn load_config(&mut self) -> Result<()> {
    let paths = self.get_or_build_paths()?;
    if paths.config_file_path.exists() {
      let config_string = fs::read_to_string(&paths.config_file_path)?;
      let config_yml: ClientConfig = serde_yaml::from_str(&config_string)?;

      self.cookie = config_yml.cookie;
      self.lang = if config_yml.lang.is_empty() {
        default_lang()
      } else {
        config_yml.lang
      };
      self.region = if config_yml.region.is_empty() {
        default_region()
      } else {
        config_yml.region
      };

      Ok(())
    } else {
      println!("{}", BANNER);
      println!(
        "Config will be saved to {}",
        paths.config_file_path.display()
      );

      println!("\nYouTube Music setup:\n");
      println!(
        "  YouTube Music has no official API. You can use this app anonymously,\n  but your library, likes and history require a browser session cookie.\n"
      );
      println!("  To export your cookie:");
      println!("   1. Open https://music.youtube.com in your browser and log in");
      println!("   2. Open developer tools -> Network, reload, and select a request to music.youtube.com");
      println!("   3. Copy the request's `Cookie` header (it must contain SAPISID)");
      println!("   4. Paste it below (or press Enter to continue anonymously)\n");

      let mut cookie = String::new();
      print!("Cookie header (optional): ");
      std::io::stdout().flush()?;
      stdin().read_line(&mut cookie)?;
      let cookie = cookie.trim().to_string();

      let config_yml = ClientConfig {
        cookie: if cookie.is_empty() {
          None
        } else {
          Some(cookie)
        },
        lang: default_lang(),
        region: default_region(),
      };

      let content_yml = serde_yaml::to_string(&config_yml)?;
      let mut new_config = fs::File::create(&paths.config_file_path)?;
      write!(new_config, "{}", content_yml)?;

      self.cookie = config_yml.cookie;
      self.lang = config_yml.lang;
      self.region = config_yml.region;

      Ok(())
    }
  }
}
