use crate::{
    error::{SearchError, SearchResult},
    types::{SearchOptions, SearchProvider, SearchResult as SearchResultType},
    utils::{debug, http::HttpClient},
};
use serde::Deserialize;
use std::collections::HashMap;

// 1. Define how SearXNG's JSON looks so Rust can read it
#[derive(Debug, Deserialize)]
struct SearxResponse {
    results: Vec<SearxResult>,
}

#[derive(Debug, Deserialize)]
struct SearxResult {
    url: Option<String>,
    title: Option<String>,
    content: Option<String>,
    pubdate: Option<String>,
}

#[derive(Debug)]
pub struct SearxNGProvider {
    base_url: String,
    http_client: HttpClient,
}

impl SearxNGProvider {
    pub fn new(base_url: &str) -> SearchResult<Self> {
        if base_url.is_empty() {
            return Err(SearchError::ConfigError(
                "SearXNG base URL is required".to_string(),
            ));
        }

        Ok(Self {
            base_url: base_url.to_string(),
            http_client: HttpClient::new(),
        })
    }
}

#[async_trait::async_trait]
impl SearchProvider for SearxNGProvider {
    fn name(&self) -> &str {
        "searxng"
    }

    async fn search(&self, options: &SearchOptions) -> SearchResult<Vec<SearchResultType>> {
        // 2. Build the URL with query parameters (?q=...&format=json)
        let mut params = HashMap::new();
        params.insert("q".to_string(), options.query.clone());
        params.insert("format".to_string(), "json".to_string());

        // Use the utility function from your own http.rs
        let base_search_url = format!("{}/search", self.base_url.trim_end_matches('/'));
        let url = crate::utils::http::build_url(&base_search_url, params)?;

        debug::log_request(
            &options.debug,
            "SearXNG Search request",
            &format!("url: {}", url),
        );

        // 3. Get the response as a plain String first
        let response_text = self.http_client.get_text(&url).await?;

        // 4. Convert that String into our Rust structs (JSON parsing)
        let searx_data: SearxResponse = serde_json::from_str(&response_text)
            .map_err(|e| SearchError::ParseError(format!("SearXNG JSON error: {}", e)))?;

        // 5. Transform SearXNG results into the format the app expects
        let mut results = Vec::new();
        let max_results = options.max_results.unwrap_or(10) as usize;

        for item in searx_data.results.into_iter().take(max_results) {
            if let (Some(url), Some(title)) = (item.url, item.title) {
                let domain = crate::utils::http::extract_domain(&url);

                results.push(SearchResultType {
                    url,
                    title: crate::utils::http::normalize_text(&title),
                    snippet: item.content.map(|c| crate::utils::http::normalize_text(&c)),
                    domain,
                    published_date: item.pubdate,
                    provider: Some("searxng".to_string()),
                    raw: None,
                });
            }
        }

        Ok(results)
    }

    fn config(&self) -> HashMap<String, String> {
        let mut config = HashMap::new();
        config.insert("base_url".to_string(), self.base_url.clone());
        config
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_searxng_provider_new() {
        let provider = SearxNGProvider::new("https://searx.be");
        assert!(provider.is_ok());
        assert_eq!(provider.unwrap().name(), "searxng");
    }

    #[test]
    fn test_searxng_empty_url() {
        let provider = SearxNGProvider::new("");
        assert!(provider.is_err());
    }
}
