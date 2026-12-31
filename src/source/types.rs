use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImageItem {
    pub name: String,
    pub url: String,
    pub url_p: String,
    pub url_hs: String,
    pub description: String,
    pub copyright: String,
    pub copyright_link: String,
    pub source_link: String,
    pub author: String,
    pub location: String,
}

impl ImageItem {
    pub fn preferred_url(&self, quality_first: bool) -> &str {
        if quality_first && !self.url_hs.is_empty() {
            &self.url_hs
        } else if !self.url.is_empty() {
            &self.url
        } else {
            &self.url_hs
        }
    }

    pub fn preview_url(&self, quality_first: bool) -> &str {
        if !self.url_p.is_empty() {
            &self.url_p
        } else {
            self.preferred_url(quality_first)
        }
    }

    pub fn display_caption(&self) -> String {
        if !self.copyright.trim().is_empty() {
            self.copyright.clone()
        } else if !self.name.trim().is_empty() {
            self.name.clone()
        } else if !self.description.trim().is_empty() {
            self.description.clone()
        } else if !self.author.trim().is_empty() {
            format!("Photo by {}", self.author)
        } else {
            String::new()
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct ArchiveParam {
    pub current: usize,
    pub page_size: usize,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ArchiveResponse {
    pub items: Vec<ImageItem>,
    pub end: bool,
    pub current: usize,
    pub page_size: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperSource {
    #[default]
    Bing,
    Spotlight,
    Wallhaven,
}

impl WallpaperSource {
    pub const ALL: &'static [Self] = &[Self::Bing, Self::Spotlight, Self::Wallhaven];

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "spotlight" => Self::Spotlight,
            "wallhaven" => Self::Wallhaven,
            _ => Self::Bing,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bing => "bing",
            Self::Spotlight => "spotlight",
            Self::Wallhaven => "wallhaven",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Bing => "Bing 每日壁纸",
            Self::Spotlight => "Windows 聚焦",
            Self::Wallhaven => "Wallhaven 精选",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Bing => "Bing",
            Self::Spotlight => "聚焦",
            Self::Wallhaven => "Wallhaven",
        }
    }
}

impl<'de> Deserialize<'de> for WallpaperSource {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Ok(Self::from_str_lossy(&raw))
    }
}
