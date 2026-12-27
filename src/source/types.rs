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

#[derive(Debug, Clone)]
pub struct SourceDescription {
    pub name: &'static str,
    pub description: &'static str,
    pub enabled: bool,
}
