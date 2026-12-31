pub mod gallery;
pub mod home;
pub mod local;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    More,
    Local,
}
