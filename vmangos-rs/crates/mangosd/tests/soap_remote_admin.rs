//! SOAP remote admin regression (JEF-55 slice 2).
//!
//! Fork-exact pins for the config gate (`Master.cpp:275-279`), the
//! auth verdicts (`MaNGOSsoap.cpp:81-105`: 401 for missing, unknown,
//! or wrong-password credentials; 403 below `SEC_ADMINISTRATOR`),
//! the op shape (`soapStub.h:36-73`), the empty-command sender fault,
//! and the success/fault envelopes. Fixture credentials are
//! obviously fake and live only in this test.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;

use mangos_config::Config;
use mangos_db::world_auth::RaAccountRow;
use mangos_protocol::srp::{bn_from_hex, bn_to_hex, calculate_verifier, sha_pass_hash};
use mangosd::remote_admin::RaAccountLookup;
use mangosd::soap::{
    EMPTY_COMMAND_FAULT_DETAIL, EMPTY_COMMAND_FAULT_STRING, SOAP_HTTP_FORBIDDEN,
    SOAP_HTTP_UNAUTHORIZED, SOAP_NAMESPACE, SoapAuthDecision, SoapEndpoint, decide_soap_auth,
    extract_soap_command, handle_soap_connection, parse_basic_auth, respond_to_soap_request,
};
use mangosd::{ServerConfig, security};

fn cfg(text: &str) -> Config {
    Config::parse(text.as_bytes())
}

#[test]
fn soap_gate_defaults_off_fork_exact() {
    let server = ServerConfig::from_config(&cfg("RealmID = 1\n"));
    assert!(!server.soap_enable);
    assert_eq!(server.soap_bind_ip, IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert_eq!(server.soap_port, 7878);
    assert_eq!(
        SoapEndpoint::default_closed().bind_ip,
        IpAddr::V4(Ipv4Addr::LOCALHOST)
    );
}

#[test]
fn soap_gate_reads_all_keys() {
    let server = ServerConfig::from_config(&cfg("RealmID = 1\n\
         SOAP.Enabled = 1\n\
         SOAP.IP = 0.0.0.0\n\
         SOAP.Port = 7879\n"));
    assert!(server.soap_enable);
    assert_eq!(server.soap_bind_ip, IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    assert_eq!(server.soap_port, 7879);
}

/// Obviously-fake fixture account; the verifier is derived with the
/// same SRP helpers the realmd port uses.
fn fixture_account(security: u8) -> RaAccountRow {
    let salt_hex = "3B1F7A2C9D4E5F60817293A4B5C6D7E8F90A1B2C3D4E5F60718293A4B5C6D";
    let salt = bn_from_hex(salt_hex).expect("fixture salt");
    let verifier = calculate_verifier(&sha_pass_hash("SOAP-TESTUSER", "soap-testpass-4"), &salt);
    RaAccountRow {
        id: 9,
        security,
        salt_hex: salt_hex.to_owned(),
        verifier_hex: bn_to_hex(&verifier),
    }
}

#[test]
fn soap_auth_missing_credentials_are_401() {
    assert_eq!(
        decide_soap_auth(None, None, None),
        SoapAuthDecision::Deny {
            status: SOAP_HTTP_UNAUTHORIZED
        }
    );
    assert_eq!(
        decide_soap_auth(Some("SOAP-TESTUSER"), None, None),
        SoapAuthDecision::Deny {
            status: SOAP_HTTP_UNAUTHORIZED
        }
    );
    assert_eq!(
        decide_soap_auth(Some(""), Some("soap-testpass-4"), None),
        SoapAuthDecision::Deny {
            status: SOAP_HTTP_UNAUTHORIZED
        }
    );
    let row = fixture_account(security::ADMINISTRATOR);
    assert_eq!(
        decide_soap_auth(Some("SOAP-TESTUSER"), Some(""), Some(&row)),
        SoapAuthDecision::Deny {
            status: SOAP_HTTP_UNAUTHORIZED
        }
    );
}

#[test]
fn soap_auth_unknown_user_and_wrong_password_are_401() {
    let row = fixture_account(security::ADMINISTRATOR);
    assert_eq!(
        decide_soap_auth(Some("SOAP-TESTUSER"), Some("wrongpass"), Some(&row)),
        SoapAuthDecision::Deny {
            status: SOAP_HTTP_UNAUTHORIZED
        }
    );
    assert_eq!(
        decide_soap_auth(Some("SOAP-TESTUSER"), Some("soap-testpass-4"), None),
        SoapAuthDecision::Deny {
            status: SOAP_HTTP_UNAUTHORIZED
        }
    );
    let mut tampered = fixture_account(security::ADMINISTRATOR);
    tampered.verifier_hex = "00".to_owned();
    assert_eq!(
        decide_soap_auth(
            Some("SOAP-TESTUSER"),
            Some("soap-testpass-4"),
            Some(&tampered)
        ),
        SoapAuthDecision::Deny {
            status: SOAP_HTTP_UNAUTHORIZED
        }
    );
}

#[test]
fn soap_auth_below_administrator_is_403() {
    // The fork's floor is the fixed `SEC_ADMINISTRATOR`, not the
    // configurable `Ra.MinLevel`: gamemaster and developer logins
    // with correct passwords still refuse with 403.
    for level in [security::PLAYER, security::GAMEMASTER, security::DEVELOPER] {
        let row = fixture_account(level);
        assert_eq!(
            decide_soap_auth(Some("SOAP-TESTUSER"), Some("soap-testpass-4"), Some(&row)),
            SoapAuthDecision::Deny {
                status: SOAP_HTTP_FORBIDDEN
            },
            "level {level} must be 403"
        );
    }
}

#[test]
fn soap_auth_admin_accepts_without_level_promotion() {
    // Acceptance carries only the account id: the fork executes at
    // `SEC_CONSOLE` by construction (`CliCommandHolder` takes
    // `SEC_CONSOLE`), never by promoting the stored level.
    let row = fixture_account(security::ADMINISTRATOR);
    assert_eq!(
        decide_soap_auth(Some("SOAP-TESTUSER"), Some("soap-testpass-4"), Some(&row)),
        SoapAuthDecision::Accept { account_id: 9 }
    );
}

/// In-memory account store for the request-level tests.
struct FakeSoapStore {
    rows: HashMap<String, RaAccountRow>,
}

impl RaAccountLookup for FakeSoapStore {
    fn lookup(&self, username: &str) -> Option<RaAccountRow> {
        self.rows.get(username).cloned()
    }
}

fn soap_server_with(row: RaAccountRow) -> mangosd::soap::SoapServer {
    let log = Arc::new(
        mangos_log::Log::open(
            std::path::Path::new(""),
            "",
            false,
            mangos_log::Level::Debug,
        )
        .expect("disabled log"),
    );
    mangosd::soap::SoapServer {
        endpoint: SoapEndpoint::default_closed(),
        table: Arc::new(mangosd::commands::CommandTable::new()),
        strings: Arc::new(mangos_world_data::strings::MangosStrings::default()),
        store: Arc::new(FakeSoapStore {
            rows: HashMap::from([("SOAP-TESTUSER".to_owned(), row)]),
        }),
        log,
    }
}

/// Minimal base64 encoder (test-only; fixture credentials only).
fn b64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let mut unit: u32 = 0;
        for &byte in chunk {
            unit = (unit << 8) | u32::from(byte);
        }
        unit <<= 8 * (3 - chunk.len());
        let chars = if chunk.len() == 3 { 4 } else { chunk.len() + 1 };
        for index in 0..4 {
            if index < chars {
                out.push(ALPHABET[((unit >> (18 - 6 * index)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn basic_header(user: &str, pass: &str) -> String {
    format!("Basic {}", b64_encode(format!("{user}:{pass}").as_bytes()))
}

fn soap_body(command: &str) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\"?><SOAP-ENV:Envelope \
         xmlns:SOAP-ENV=\"http://schemas.xmlsoap.org/soap/envelope/\" \
         xmlns:ns1=\"{SOAP_NAMESPACE}\"><SOAP-ENV:Body>\
         <ns1:executeCommand><command>{command}</command></ns1:executeCommand>\
         </SOAP-ENV:Body></SOAP-ENV:Envelope>"
    )
    .into_bytes()
}

fn post_request(auth: Option<&str>, body: &[u8]) -> Vec<u8> {
    let mut head = format!(
        "POST / HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: text/xml\r\nContent-Length: {}\r\n",
        body.len()
    );
    if let Some(auth) = auth {
        head.push_str("Authorization: ");
        head.push_str(auth);
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    let mut raw = head.into_bytes();
    raw.extend_from_slice(body);
    raw
}

fn status_line(response: &[u8]) -> &str {
    let text = std::str::from_utf8(response).expect("response is ASCII");
    text.split("\r\n").next().unwrap_or("")
}

fn response_body(response: &[u8]) -> &str {
    let text = std::str::from_utf8(response).expect("response is ASCII");
    text.split("\r\n\r\n").nth(1).unwrap_or("")
}

#[test]
fn soap_request_rejects_missing_and_malformed_auth_with_401() {
    let server = soap_server_with(fixture_account(security::ADMINISTRATOR));
    let body = soap_body("help");
    for auth in [
        None,
        Some("Bearer abcdef"),
        Some("Basic !!!not-base64!!!"),
        Some("Basic bm9jb2xvbg=="),
    ] {
        let raw = post_request(auth, &body);
        let response = respond_to_soap_request(&raw, &server, "test-peer");
        assert_eq!(
            status_line(&response),
            "HTTP/1.1 401 Unauthorized",
            "auth {auth:?}"
        );
    }
}

#[test]
fn soap_request_unknown_user_and_wrong_password_are_401() {
    let server = soap_server_with(fixture_account(security::ADMINISTRATOR));
    let body = soap_body("help");
    let raw = post_request(Some(&basic_header("SOAP-TESTUSER", "wrongpass")), &body);
    assert_eq!(
        status_line(&respond_to_soap_request(&raw, &server, "test-peer")),
        "HTTP/1.1 401 Unauthorized"
    );
    let raw = post_request(Some(&basic_header("NOSUCH-USER", "soap-testpass-4")), &body);
    assert_eq!(
        status_line(&respond_to_soap_request(&raw, &server, "test-peer")),
        "HTTP/1.1 401 Unauthorized"
    );
}

#[test]
fn soap_request_low_gmlevel_is_403() {
    let server = soap_server_with(fixture_account(security::GAMEMASTER));
    let body = soap_body("help");
    let raw = post_request(
        Some(&basic_header("SOAP-TESTUSER", "soap-testpass-4")),
        &body,
    );
    assert_eq!(
        status_line(&respond_to_soap_request(&raw, &server, "test-peer")),
        "HTTP/1.1 403 Forbidden"
    );
}

#[test]
fn soap_request_admin_help_succeeds_with_result_envelope() {
    let server = soap_server_with(fixture_account(security::ADMINISTRATOR));
    let body = soap_body("help");
    let raw = post_request(
        Some(&basic_header("SOAP-TESTUSER", "soap-testpass-4")),
        &body,
    );
    let response = respond_to_soap_request(&raw, &server, "test-peer");
    assert_eq!(status_line(&response), "HTTP/1.1 200 OK");
    let envelope = response_body(&response);
    assert!(envelope.contains("<ns1:executeCommandResponse>"));
    assert!(envelope.contains("<result>"));
    assert!(envelope.contains(&format!("xmlns:ns1=\"{SOAP_NAMESPACE}\"")));
}

#[test]
fn soap_request_empty_command_is_sender_fault() {
    let server = soap_server_with(fixture_account(security::ADMINISTRATOR));
    let auth = basic_header("SOAP-TESTUSER", "soap-testpass-4");
    // Absent element (the fork's null-`command` arm) and empty
    // element (the empty-string arm) take the same fault.
    let absent = format!(
        "<?xml version=\"1.0\"?><SOAP-ENV:Envelope \
         xmlns:SOAP-ENV=\"http://schemas.xmlsoap.org/soap/envelope/\">\
         <SOAP-ENV:Body><ns1:executeCommand xmlns:ns1=\"{SOAP_NAMESPACE}\"/>\
         </SOAP-ENV:Body></SOAP-ENV:Envelope>"
    )
    .into_bytes();
    for body in [absent, soap_body("")] {
        let raw = post_request(Some(&auth), &body);
        let response = respond_to_soap_request(&raw, &server, "test-peer");
        assert_eq!(status_line(&response), "HTTP/1.1 500 Internal Server Error");
        let envelope = response_body(&response);
        assert!(envelope.contains("<faultcode>SOAP-ENV:Server</faultcode>"));
        assert!(envelope.contains(&format!(
            "<faultstring>{EMPTY_COMMAND_FAULT_STRING}</faultstring>"
        )));
        assert!(envelope.contains(&format!("<detail>{EMPTY_COMMAND_FAULT_DETAIL}</detail>")));
    }
}

#[test]
fn soap_request_failed_command_is_fault_with_output() {
    // The fork's handler-false path returns the print buffer as both
    // faultstring and detail (`soap_sender_fault(soap, printBuffer,
    // printBuffer)`); no live handler runs yet (named remainder).
    let server = soap_server_with(fixture_account(security::ADMINISTRATOR));
    let raw = post_request(
        Some(&basic_header("SOAP-TESTUSER", "soap-testpass-4")),
        &soap_body("nosuchcommandxyz"),
    );
    let response = respond_to_soap_request(&raw, &server, "test-peer");
    assert_eq!(status_line(&response), "HTTP/1.1 500 Internal Server Error");
    let envelope = response_body(&response);
    assert!(envelope.contains("<faultcode>SOAP-ENV:Server</faultcode>"));
    let faultstring = envelope
        .split("<faultstring>")
        .nth(1)
        .and_then(|rest| rest.split("</faultstring>").next())
        .unwrap_or("");
    let detail = envelope
        .split("<detail>")
        .nth(1)
        .and_then(|rest| rest.split("</detail>").next())
        .unwrap_or("");
    assert!(!faultstring.is_empty());
    assert_eq!(faultstring, detail);
}

#[test]
fn soap_command_entities_round_trip() {
    assert_eq!(
        extract_soap_command("<command>a &amp; b &lt;c&gt;</command>"),
        Some("a & b <c>".to_owned())
    );
    assert_eq!(extract_soap_command("<command/>"), Some(String::new()));
    assert_eq!(extract_soap_command("<nocommand/>"), None);
    assert_eq!(
        mangosd::soap::xml_escape("a & b <c>"),
        "a &amp; b &lt;c&gt;"
    );
    // A command with entities dispatches on the unescaped text.
    let server = soap_server_with(fixture_account(security::ADMINISTRATOR));
    let raw = post_request(
        Some(&basic_header("SOAP-TESTUSER", "soap-testpass-4")),
        &soap_body("nosuchcommandxyz &amp; more"),
    );
    let response = respond_to_soap_request(&raw, &server, "test-peer");
    assert_eq!(status_line(&response), "HTTP/1.1 500 Internal Server Error");
}

#[test]
fn soap_basic_auth_parsing_pins() {
    assert_eq!(
        parse_basic_auth(&basic_header("aladdin", "opensesame")),
        Some(("aladdin".to_owned(), "opensesame".to_owned()))
    );
    assert_eq!(parse_basic_auth("Bearer token"), None);
    assert_eq!(parse_basic_auth("Basic !!!"), None);
    // A password may itself contain a colon.
    assert_eq!(
        parse_basic_auth(&basic_header("user", "a:b")),
        Some(("user".to_owned(), "a:b".to_owned()))
    );
}

#[tokio::test]
async fn soap_live_connection_accept_reject_over_wire() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let server = soap_server_with(fixture_account(security::ADMINISTRATOR));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("loopback bind");
    let address = listener.local_addr().expect("listener address");

    // One connection per case: the fork serves a single call per
    // accepted connection.
    for (auth, expected_status) in [
        (None, "HTTP/1.1 401 Unauthorized"),
        (
            Some(basic_header("SOAP-TESTUSER", "wrongpass")),
            "HTTP/1.1 401 Unauthorized",
        ),
        (
            Some(basic_header("SOAP-TESTUSER", "soap-testpass-4")),
            "HTTP/1.1 200 OK",
        ),
    ] {
        let (client, accepted) =
            tokio::join!(tokio::net::TcpStream::connect(address), listener.accept());
        let mut client = client.expect("connect");
        let (stream, _) = accepted.expect("accept");
        let task = tokio::spawn({
            let server = server.clone();
            async move {
                handle_soap_connection(stream, server).await;
            }
        });
        let raw = post_request(auth.as_deref(), &soap_body("help"));
        client.write_all(&raw).await.expect("write");
        let mut response = Vec::new();
        tokio::time::timeout(
            std::time::Duration::from_secs(10),
            client.read_to_end(&mut response),
        )
        .await
        .expect("read timeout")
        .expect("read");
        task.await.expect("server task");
        assert_eq!(status_line(&response), expected_status);
    }
}
