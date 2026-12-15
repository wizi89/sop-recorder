use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;

/// A request as the test server read it: its header lines and its body.
type Request = (Vec<String>, Vec<u8>);

/// Answers one request with `status` and `body`, and hands back the
/// request's header lines and its body. Reads the whole body first, so the client
/// never sees a reset mid-upload.
fn serve_once(
    status: &'static str,
    content_type: &'static str,
    body: &'static str,
) -> (String, mpsc::Receiver<Request>) {
    serve(vec![(status, content_type, body)])
}

/// Answers one request per entry of `answers`, in order, each with its
/// status, content type and body.
fn serve(
    answers: Vec<(&'static str, &'static str, &'static str)>,
) -> (String, mpsc::Receiver<Request>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for (status, content_type, body) in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut headers = Vec::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" || line.is_empty() {
                    break;
                }
                headers.push(line.trim_end().to_ascii_lowercase());
            }
            let length: usize = headers
                .iter()
                .find_map(|h| h.strip_prefix("content-length: "))
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            let mut sink = vec![0; length];
            reader.read_exact(&mut sink).unwrap();
            let _ = tx.send((headers, sink));
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
        }
    });
    (format!("http://{addr}"), rx)
}

const NO_SHOTS: &[UploadScreenshot] = &[];

fn shots() -> Vec<UploadScreenshot> {
    vec![
        UploadScreenshot {
            order: 1,
            bytes: b"png".to_vec(),
        },
        UploadScreenshot {
            order: 3,
            bytes: b"png".to_vec(),
        },
    ]
}

fn request(upload_key: &str) -> Upload<'_> {
    Upload {
        audio: b"RIFF",
        screenshots: NO_SHOTS,
        guide_title: "Rechnung buchen",
        skip_pii_check: false,
        pipeline_version: 1,
        generation_model: "model",
        steps: None,
        pipeline_id: None,
        upload_key,
    }
}

async fn upload(url: &str) -> Result<Accepted, String> {
    let shots = shots();
    let upload = Upload {
        screenshots: &shots,
        ..request("key-1")
    };
    upload_multipart("token", Some(url), &upload).await
}

#[tokio::test]
async fn a_202_hands_the_recording_off() {
    let (url, headers) = serve_once(
        "202 Accepted",
        "application/json",
        r#"{"job_id":"job-7","status":"processing"}"#,
    );

    let accepted = upload(&url).await.expect("the upload is accepted");

    assert!(
        matches!(&accepted, Accepted::HandedOff { job_id } if job_id == "job-7"),
        "{accepted:?}"
    );
    let (headers, _) = headers.recv().unwrap();
    assert!(
        headers.contains(&"prefer: respond-async".to_string()),
        "{headers:?}"
    );
}

/// The parts' file names come from the step numbers, never from a file on
/// disk, and the audio part is the bytes given.
#[tokio::test]
async fn the_parts_are_named_from_the_step_numbers() {
    let (url, request) = serve_once("202 Accepted", "application/json", r#"{"job_id":"j"}"#);

    upload(&url).await.expect("the upload is accepted");

    let (_, body) = request.recv().unwrap();
    let body = String::from_utf8_lossy(&body);
    for part in [
        r#"name="audio"; filename="recording.wav""#,
        r#"name="step_01"; filename="step_01.png""#,
        r#"name="step_03"; filename="step_03.png""#,
        "\"step_count\":2",
    ] {
        assert!(body.contains(part), "{part} in {body}");
    }
    assert!(body.contains("\r\n\r\nRIFF\r\n"), "{body}");
    assert!(!body.contains("renamed"), "{body}");
}

/// A server that ignores the header streams, as before.
#[tokio::test]
async fn any_other_2xx_is_the_sse_stream() {
    let (url, _) = serve_once(
        "200 OK",
        "text/event-stream",
        "event: status\ndata: {\"message\":\"x\"}\n\n",
    );

    let accepted = upload(&url).await.expect("the upload is accepted");

    assert!(matches!(accepted, Accepted::Stream(_)), "{accepted:?}");
}

/// Every attempt of one send carries the same upload key, so a server
/// that queued the first attempt's job answers the retry with that job.
#[tokio::test]
async fn every_attempt_sends_the_same_idempotency_key() {
    let (url, requests) = serve(vec![
        ("503 Service Unavailable", "text/plain", "busy"),
        ("202 Accepted", "application/json", r#"{"job_id":"job-7"}"#),
    ]);

    let accepted = upload_with_retry("token", Some(&url), 1, &request("key-1"))
        .await
        .expect("the retry is accepted");

    assert!(
        matches!(accepted, Accepted::HandedOff { .. }),
        "{accepted:?}"
    );
    for _ in 0..2 {
        let (headers, _) = requests.recv().unwrap();
        assert!(
            headers.contains(&"idempotency-key: key-1".to_string()),
            "{headers:?}"
        );
    }
}

/// Which errors get another attempt: a 202 without a job id, 5xx and
/// network errors do; 401 and every other 4xx do not.
#[test]
fn only_transient_errors_and_a_202_without_a_job_id_are_retried() {
    for (error, retried) in [
        (format!("{NO_JOB_ID} {{}}"), true),
        ("Server error (503 Service Unavailable): busy".into(), true),
        ("Server not reachable. Check your connection.".into(), true),
        ("(401 Unauthorized) Bitte anmelden".into(), false),
        ("(400 Bad Request) Ungültige Aufnahme".into(), false),
    ] {
        assert_eq!(is_retryable(&error), retried, "{error}");
    }
}

/// The server queued a job without naming it. Sending again with the same
/// upload key gets that job back instead of a second one.
#[tokio::test]
async fn a_202_without_a_job_id_is_retried() {
    let (url, _) = serve(vec![
        ("202 Accepted", "application/json", "{}"),
        ("202 Accepted", "application/json", r#"{"job_id":"job-7"}"#),
    ]);

    let accepted = upload_with_retry("token", Some(&url), 1, &request("key-1"))
        .await
        .expect("the retry names the job");

    assert!(
        matches!(&accepted, Accepted::HandedOff { job_id } if job_id == "job-7"),
        "{accepted:?}"
    );
}
