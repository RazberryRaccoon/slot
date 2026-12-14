use slot::server::Server;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const AUTH: &str = "c2xvdDoxMjM0";

fn call(port: u16, method: &str, body: &str) -> (u16, serde_json::Value) {
    let raw = format!(
        "{method} /api/achievements HTTP/1.1\r\nHost: x\r\nAuthorization: Basic {AUTH}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(raw.as_bytes()).unwrap();
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    let text = String::from_utf8_lossy(&out).into_owned();
    let status = text
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let json = text
        .split_once("\r\n\r\n")
        .and_then(|(_, b)| serde_json::from_str(b).ok())
        .unwrap_or(serde_json::Value::Null);
    (status, json)
}

#[test]
fn gamebit_shows_and_forgets_the_account_but_never_the_token() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(dir.path().to_path_buf(), 0, "1234".to_string()).unwrap();
    let port = server.port();
    let (status, json) = call(port, "GET", "");
    assert_eq!(status, 200);
    assert!(json["user"].is_null());

    let store = slot_ra::Store::on_card(dir.path());
    store.set_account("Will", "secret-token").unwrap();
    let before = slot::achievements::account_generation();
    let (_, json) = call(port, "GET", "");
    assert_eq!(json["user"], "Will");
    assert_eq!(json["waiting"], 0);
    assert!(!json.to_string().contains("secret-token"));

    // a sign-in without a password never reaches the network
    let (status, _) = call(port, "POST", r#"{"user":"Will","password":""}"#);
    assert_eq!(status, 400);

    let (status, json) = call(port, "DELETE", "");
    assert_eq!(status, 200);
    assert!(json["user"].is_null());
    assert!(store.account().is_none());
    assert!(slot::achievements::account_generation() > before);
    server.stop();
}
