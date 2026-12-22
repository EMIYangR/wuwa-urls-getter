#[derive(Clone, Debug)]
pub struct Config {
    pub index_url: String,
    pub zip_bases: Vec<String>,
    pub extra_index_urls: Vec<String>,
}
