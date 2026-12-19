use serde::{Deserialize, Serialize};

/// One term of the org glossary, as served by `GET /org/glossary`.
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct GlossaryTerm {
    pub id: String,
    pub term: String,
}

/// The org glossary: its terms, sorted by the server, and whether the caller
/// may add and delete them (in the web app; the recorder only reads).
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct OrgGlossary {
    pub terms: Vec<GlossaryTerm>,
    #[serde(default)]
    pub can_edit: bool,
}

/// Fetch the caller's org glossary with `GET /org/glossary`.
///
/// `Ok(None)` when the server answers 404: a server build without the
/// endpoint, so the glossary is not offered, which is not an error. Any other
/// non-2xx, a transport failure or a body of another shape is an error.
pub async fn fetch_glossary(
    access_token: &str,
    api_url: Option<&str>,
) -> Result<Option<OrgGlossary>, String> {
    let base_url = api_url.unwrap_or_else(|| super::auth::api_url_for_target(None));
    let url = format!("{}/org/glossary", base_url);

    let response = super::client::api_client(None)
        .get(&url)
        .header("Authorization", format!("Bearer {}", access_token))
        .send()
        .await
        .map_err(|e| format!("Glossary fetch failed: {}", e))?;

    super::client::update_required(response.status())?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(format!(
            "Glossary fetch returned HTTP {}",
            response.status()
        ));
    }

    response
        .json::<OrgGlossary>()
        .await
        .map(Some)
        .map_err(|e| format!("Glossary parse error: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// A server that answers one request with `status` and `body`, after
    /// checking it was the glossary request with the Bearer token.
    fn serve_once(status: u16, body: &'static str) -> String {
        serve_once_head(status, body).0
    }

    /// `serve_once`, plus the request head it received.
    fn serve_once_head(
        status: u16,
        body: &'static str,
    ) -> (String, std::sync::mpsc::Receiver<String>) {
        let (sender, receiver) = std::sync::mpsc::channel();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut head = String::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" || line.is_empty() {
                    break;
                }
                head.push_str(&line);
            }
            assert!(head.starts_with("GET /org/glossary "), "{head}");
            assert!(head.contains("Bearer token-1"), "{head}");
            let response = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
            stream.flush().unwrap();
            let _ = sender.send(head);
        });
        (format!("http://{}", addr), receiver)
    }

    async fn fetch(url: &str) -> Result<Option<OrgGlossary>, String> {
        fetch_glossary("token-1", Some(url)).await
    }

    #[tokio::test]
    async fn the_terms_and_the_edit_flag_are_read() {
        let url = serve_once(
            200,
            r#"{"terms":[{"id":"a1","term":"DeFi","created_at":"2026-12-02T10:00:00+00:00"},{"id":"a2","term":"Muster Portal","created_at":"2026-12-01T10:00:00+00:00"}],"can_edit":true}"#,
        );

        let glossary = fetch(&url).await.unwrap().expect("offered");

        assert!(glossary.can_edit);
        let terms: Vec<_> = glossary.terms.iter().map(|t| t.term.as_str()).collect();
        assert_eq!(terms, ["DeFi", "Muster Portal"]);
        assert_eq!(glossary.terms[0].id, "a1");
    }

    #[tokio::test]
    async fn the_request_carries_the_recorder_version() {
        let (url, head) = serve_once_head(200, r#"{"terms":[]}"#);

        fetch(&url).await.unwrap();

        let head = head.recv().unwrap().to_lowercase();
        let expected = format!("x-recorder-version: {}\r\n", env!("CARGO_PKG_VERSION"));
        assert!(head.contains(&expected), "{head}");
        let agent = format!(
            "user-agent: cogniclone-recorder/{}\r\n",
            env!("CARGO_PKG_VERSION")
        );
        assert!(head.contains(&agent), "{head}");
    }

    #[tokio::test]
    async fn a_426_asks_for_an_update() {
        let url = serve_once(426, r#"{"detail":"Upgrade Required"}"#);

        let error = fetch(&url).await.expect_err("426 is a refusal");

        assert_eq!(
            error,
            "Bitte aktualisiere den Recorder auf die neueste Version."
        );
    }

    #[tokio::test]
    async fn a_404_means_the_server_does_not_offer_the_glossary() {
        let url = serve_once(404, r#"{"detail":"Not Found"}"#);

        assert_eq!(fetch(&url).await, Ok(None));
    }

    #[tokio::test]
    async fn another_refusal_is_an_error() {
        let url = serve_once(403, r#"{"detail":"No organization membership found."}"#);

        let error = fetch(&url).await.expect_err("403 is not 'not offered'");

        assert!(error.contains("403"), "{error}");
    }

    #[tokio::test]
    async fn a_body_of_another_shape_is_an_error() {
        let url = serve_once(200, "<html>Gateway</html>");

        assert!(fetch(&url).await.is_err());
    }

    #[tokio::test]
    async fn an_unreachable_server_is_an_error() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);

        let error = fetch(&url).await.expect_err("nothing listens");

        assert!(error.contains("Glossary fetch failed"), "{error}");
    }
}
