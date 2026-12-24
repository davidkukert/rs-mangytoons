//! Public pages whose text is written in the panel.

text_enum! {
    pub enum SitePage {
        About => "about",
        Terms => "terms",
        Privacy => "privacy",
        Copyright => "copyright",
    }
}

/// Characters of a page.
pub const MAX_PAGE_BODY: usize = 60_000;
