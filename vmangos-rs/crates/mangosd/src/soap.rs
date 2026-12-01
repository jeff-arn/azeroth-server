//! SOAP remote admin (`vmangos/src/mangosd/remote/soap/MaNGOSsoap.cpp`,
//! gSOAP stub `vmangos/dep/gsoap/soapStub.h`).
//!
//! Slice 2 of the admin-surfaces epic (JEF-55): the config gate, the
//! HTTP listener, the `ns1:executeCommand` op, and fork-exact
//! authentication. Command rendering shares the slice-1 executor seam
//! (`remote_admin::render_ra_command` over the shared `CommandTable`
//! at the fork's `SEC_CONSOLE` level): every known-and-available
//! command renders the fork's handler-false text, exactly like RA,
//! because live world-thread dispatch (the `CliCommandHolder` queue +
//! promise wait, `MaNGOSsoap.cpp:112-121`) has no Rust counterpart
//! yet. That live dispatch is the named remainder for both surfaces.
//!
//! Fork sources: `Master.cpp:272-279` (gate + bind), `MaNGOSsoap.h/…cpp`
//! (timeouts, backlog, bind/log lines, `ns1__executeCommand`
//! verdicts), `soapStub.h:36-73` (op shape: optional `command` in,
//! optional `result` out, namespace `urn:MaNGOS`),
//! `AccountMgr.cpp` (`CheckPassword` verifier check, `GetSecurity`
//! max rule), `Common.h:144-145` (`SEC_ADMINISTRATOR`,
//! `SEC_CONSOLE`), `Chat.cpp` `CliHandler` (console-only
//! availability, shared with RA).
//!
//! SOAP differs from RA in two fork-exact ways: the floor is the
//! fixed `SEC_ADMINISTRATOR`, not the configurable `Ra.MinLevel`,
//! and there is no restricted/console promotion — an accepted
//! account always executes at `SEC_CONSOLE`, like the fork's
//! `CliCommandHolder(accountId, SEC_CONSOLE, …)`.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};

use mangos_log::{Level, Log};
use mangos_protocol::srp::{bn_from_hex, calculate_verifier, sha_pass_hash};
use mangos_world_data::strings::MangosStrings;

use crate::commands::CommandTable;
use crate::remote_admin::{RaAccountLookup, render_ra_command};
use crate::security;

/// Listener endpoint (`Master.cpp:275-279`): bound only when
/// `SOAP.Enabled` is set — default off, nothing listens otherwise.
#[derive(Clone, Copy, Debug)]
pub struct SoapEndpoint {
    /// `SOAP.Enabled` (default false).
    pub enable: bool,
    /// `SOAP.IP` (default `127.0.0.1`).
    pub bind_ip: IpAddr,
    /// `SOAP.Port` (default 7878).
    pub port: u16,
}

impl SoapEndpoint {
    /// Fork defaults (`Master.cpp:275-278`): disabled, loopback, 7878.
    #[must_use]
    pub fn default_closed() -> Self {
        Self {
            enable: false,
            bind_ip: IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
            port: 7878,
        }
    }
}

/// `soap->recv_timeout` / `soap->send_timeout`
/// (`MaNGOSsoap.cpp:60-61`).
pub const SOAP_IO_TIMEOUT: Duration = Duration::from_secs(5);
/// `acceptBacklogCount` (`MaNGOSsoap.cpp:63`).
pub const SOAP_ACCEPT_BACKLOG: u32 = 50;
/// Cap on one HTTP request (headers + body). The fork leans on
/// gSOAP's own limits; this keeps a stray client from growing the
/// read buffer without bound.
pub const MAX_SOAP_REQUEST_BYTES: usize = 1024 * 1024;
/// `HTTP 401` for missing/unknown/bad credentials
/// (`MaNGOSsoap.cpp:82-99` return `401` three ways).
pub const SOAP_HTTP_UNAUTHORIZED: u16 = 401;
/// `HTTP 403` for a valid login below `SEC_ADMINISTRATOR`
/// (`MaNGOSsoap.cpp:101-105`).
pub const SOAP_HTTP_FORBIDDEN: u16 = 403;
/// Empty-`command` sender fault (`MaNGOSsoap.cpp:107-108`).
pub const EMPTY_COMMAND_FAULT_STRING: &str = "Parameter 'command' can not be empty";
/// Empty-`command` sender fault detail (`MaNGOSsoap.cpp:108`).
pub const EMPTY_COMMAND_FAULT_DETAIL: &str = "The supplied command was an empty string";
/// SOAP namespace (`MaNGOSsoap.cpp:137`, `{"ns1", "urn:MaNGOS"}`).
pub const SOAP_NAMESPACE: &str = "urn:MaNGOS";

/// Outcome of the fork's `ns1__executeCommand` security checks
/// (`MaNGOSsoap.cpp:81-105`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SoapAuthDecision {
    /// All checks passed; the caller executes at `SEC_CONSOLE`
    /// (the fork passes `SEC_CONSOLE` to `CliCommandHolder`, so no
    /// effective level travels with the accept).
    Accept { account_id: u32 },
    /// Reject with the fork's HTTP status: 401 for missing,
    /// unknown, or wrong-password credentials; 403 for a valid
    /// login whose level is below `SEC_ADMINISTRATOR`.
    Deny { status: u16 },
}

/// Fork-exact SOAP auth (`MaNGOSsoap.cpp:81-105`): missing
/// credentials reject with 401, unknown user rejects with 401, the
/// SRP verifier check (`AccountMgr::CheckPassword`, which hashes
/// `UPPER(username):UPPER(password)`) rejects with 401, and a level
/// below the fixed `SEC_ADMINISTRATOR` floor rejects with 403.
#[must_use]
pub fn decide_soap_auth(
    username: Option<&str>,
    password: Option<&str>,
    account: Option<&mangos_db::world_auth::RaAccountRow>,
) -> SoapAuthDecision {
    let (Some(username), Some(password)) = (username, password) else {
        return SoapAuthDecision::Deny {
            status: SOAP_HTTP_UNAUTHORIZED,
        };
    };
    if username.is_empty() || password.is_empty() {
        return SoapAuthDecision::Deny {
            status: SOAP_HTTP_UNAUTHORIZED,
        };
    }
    let Some(account) = account else {
        return SoapAuthDecision::Deny {
            status: SOAP_HTTP_UNAUTHORIZED,
        };
    };
    let salt = bn_from_hex(&account.salt_hex).unwrap_or_default();
    let expected = calculate_verifier(&sha_pass_hash(username, password), &salt);
    let stored = bn_from_hex(&account.verifier_hex).unwrap_or_default();
    if expected != stored {
        return SoapAuthDecision::Deny {
            status: SOAP_HTTP_UNAUTHORIZED,
        };
    }
    if account.security < security::ADMINISTRATOR {
        return SoapAuthDecision::Deny {
            status: SOAP_HTTP_FORBIDDEN,
        };
    }
    SoapAuthDecision::Accept {
        account_id: account.id,
    }
}

/// Base64 alphabet value (RFC 7617 `Basic` credentials).
fn base64_value(byte: u8) -> Option<u32> {
    match byte {
        b'A'..=b'Z' => Some(u32::from(byte - b'A')),
        b'a'..=b'z' => Some(u32::from(byte - b'a') + 26),
        b'0'..=b'9' => Some(u32::from(byte - b'0') + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Minimal base64 decode for `Authorization: Basic` payloads; `None`
/// on any malformed input (the fork then sees no usable credentials
/// and answers 401).
#[must_use]
pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let input = input.trim();
    if input.is_empty() || input.len() % 4 != 0 {
        return None;
    }
    let bytes = input.as_bytes();
    // Padding may only close the input: at most two `=` at the very
    // end, never in the middle.
    let data_end = bytes
        .iter()
        .position(|&byte| byte == b'=')
        .unwrap_or(bytes.len());
    let padding = bytes.len() - data_end;
    if padding > 2 || bytes[data_end..].iter().any(|&byte| byte != b'=') {
        return None;
    }
    let mut out = Vec::with_capacity(input.len() / 4 * 3);
    let chunks: Vec<&[u8]> = bytes.chunks(4).collect();
    for (chunk_index, chunk) in chunks.iter().enumerate() {
        // Only the final chunk carries the padding.
        let pad = if chunk_index + 1 == chunks.len() {
            padding
        } else {
            0
        };
        let mut unit: u32 = 0;
        for (index, &byte) in chunk.iter().enumerate() {
            if index >= 4 - pad {
                if byte != b'=' {
                    return None;
                }
            } else {
                unit = (unit << 6) | base64_value(byte)?;
            }
        }
        // `unit` holds fewer than 24 bits when padded; shift the
        // collected bits up to the top before emitting bytes.
        unit <<= 6 * pad;
        out.push((unit >> 16) as u8);
        if pad < 2 {
            out.push((unit >> 8) as u8);
        }
        if pad == 0 {
            out.push(unit as u8);
        }
    }
    Some(out)
}

/// `Authorization: Basic base64(user:password)` (gSOAP fills
/// `soap->userid`/`soap->passwd` from this header). `None` when the
/// header is absent or malformed — the fork's null-credential path
/// to 401.
#[must_use]
pub fn parse_basic_auth(header: &str) -> Option<(String, String)> {
    let (scheme, payload) = header.split_once(char::is_whitespace)?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    let decoded = base64_decode(payload.trim())?;
    let text = String::from_utf8(decoded).ok()?;
    let (user, pass) = text.split_once(':')?;
    Some((user.to_owned(), pass.to_owned()))
}

/// Namespace-agnostic `<command>` element text of an
/// `ns1:executeCommand` body (`soapStub.h:60-64`: the element is the
/// optional `xsd:string command`). `None` when the element is absent
/// (the fork's null-`command` arm); `Some("")` for an empty or
/// self-closing element (the fork's empty-string arm). Both arms
/// take the same empty-command fault, exactly like the fork.
#[must_use]
pub fn extract_soap_command(body: &str) -> Option<String> {
    let start = body.find("<command")?;
    let after_tag = &body[start + "<command".len()..];
    let tag_end = after_tag.find('>')?;
    let tag = &after_tag[..tag_end];
    if tag.trim_end().ends_with('/') {
        return Some(String::new());
    }
    let content = &after_tag[tag_end + 1..];
    let end = content.find("</command>")?;
    Some(xml_unescape(&content[..end]))
}

/// XML text unescape for command content (what gSOAP applies when
/// filling `command`).
#[must_use]
pub fn xml_unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp + 1..];
        let Some(semi) = rest.find(';') else {
            out.push('&');
            break;
        };
        let entity = &rest[..semi];
        rest = &rest[semi + 1..];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {
                let codepoint = entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"))
                    .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| {
                        entity
                            .strip_prefix('#')
                            .and_then(|dec| dec.parse::<u32>().ok())
                    });
                if let Some(ch) = codepoint.and_then(char::from_u32) {
                    out.push(ch);
                } else {
                    out.push('&');
                    out.push_str(entity);
                    out.push(';');
                }
            }
        }
    }
    out.push_str(rest);
    out
}

/// XML text escape for SOAP string output (what gSOAP applies when
/// serializing `result` / fault strings).
#[must_use]
pub fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

/// `ns1:executeCommandResponse` envelope (`soapStub.h:42-47`).
#[must_use]
pub fn success_envelope(result: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <SOAP-ENV:Envelope xmlns:SOAP-ENV=\"http://schemas.xmlsoap.org/soap/envelope/\" \
         xmlns:ns1=\"{SOAP_NAMESPACE}\"><SOAP-ENV:Body>\
         <ns1:executeCommandResponse><result>{}</result></ns1:executeCommandResponse>\
         </SOAP-ENV:Body></SOAP-ENV:Envelope>",
        xml_escape(result)
    )
}

/// `SOAP-ENV:Server` sender fault (`soap_sender_fault(soap, string,
/// detail)`: faultstring plus detail, like `MaNGOSsoap.cpp:108,125`).
#[must_use]
pub fn fault_envelope(fault_string: &str, detail: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <SOAP-ENV:Envelope xmlns:SOAP-ENV=\"http://schemas.xmlsoap.org/soap/envelope/\">\
         <SOAP-ENV:Body><SOAP-ENV:Fault><faultcode>SOAP-ENV:Server</faultcode>\
         <faultstring>{}</faultstring><detail>{}</detail>\
         </SOAP-ENV:Fault></SOAP-ENV:Body></SOAP-ENV:Envelope>",
        xml_escape(fault_string),
        xml_escape(detail)
    )
}

fn http_reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        500 => "Internal Server Error",
        _ => "Error",
    }
}

/// One HTTP/1.1 response with `Connection: close` (the fork serves
/// one SOAP call per accepted connection, `SoapThreadBody`).
#[must_use]
pub fn http_response(status: u16, extra_headers: &[(&str, &str)], body: &[u8]) -> Vec<u8> {
    let mut head = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: text/xml; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n",
        http_reason(status),
        body.len()
    );
    for (name, value) in extra_headers {
        head.push_str(name);
        head.push_str(": ");
        head.push_str(value);
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    let mut out = head.into_bytes();
    out.extend_from_slice(body);
    out
}

/// Parsed SOAP HTTP request: only `POST` carries the op; any other
/// method is refused with 405.
pub struct SoapHttpRequest {
    pub method_is_post: bool,
    pub auth_header: Option<String>,
    pub body: Vec<u8>,
}

/// Split a raw request into head and body (`None` when the headers
/// never terminate or breach the request cap).
#[must_use]
pub fn parse_soap_http(raw: &[u8]) -> Option<SoapHttpRequest> {
    let text = std::str::from_utf8(raw).ok()?;
    let (head, body) = text
        .find("\r\n\r\n")
        .map(|pos| (&text[..pos], &raw[pos + 4..]))
        .or_else(|| text.find("\n\n").map(|pos| (&text[..pos], &raw[pos + 2..])))?;
    let mut lines = head.split('\n');
    let request_line = lines.next().unwrap_or("");
    let method = request_line.split_whitespace().next().unwrap_or_default();
    let mut auth_header = None;
    let mut content_length: usize = 0;
    for line in lines {
        let line = line.trim_end_matches('\r');
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case("authorization") {
            auth_header = Some(value.trim().to_owned());
        } else if name.trim().eq_ignore_ascii_case("content-length") {
            content_length = value.trim().parse::<usize>().unwrap_or(0);
        }
    }
    // A declared body longer than the cap refuses up front; a body
    // longer than declared is truncated to it, like a socket read of
    // exactly `Content-Length`.
    if content_length > MAX_SOAP_REQUEST_BYTES {
        return None;
    }
    let body = body.get(..content_length.min(body.len())).unwrap_or(&[]);
    Some(SoapHttpRequest {
        method_is_post: method == "POST",
        auth_header,
        body: body.to_vec(),
    })
}

/// `WWW-Authenticate` challenge on 401 (gSOAP answers the
/// null-credential call with an empty 401; the challenge names the
/// realm for interactive clients).
const WWW_AUTHENTICATE: [(&str, &str); 1] = [("WWW-Authenticate", "Basic realm=\"MaNGOS\"")];

/// Full dispatch for one raw HTTP request: parse, fork-exact auth,
/// then the shared RA executor at `SEC_CONSOLE`
/// (`CliCommandHolder(accountId, SEC_CONSOLE, …)`). Pure over the
/// bytes plus the account store, so tests pin it without a socket.
#[must_use]
pub fn respond_to_soap_request(raw: &[u8], server: &SoapServer, _peer: &str) -> Vec<u8> {
    let Some(request) = parse_soap_http(raw) else {
        return http_response(400, &[], &[]);
    };
    if !request.method_is_post {
        return http_response(405, &[], &[]);
    }
    let Some((username, password)) = request.auth_header.as_deref().and_then(parse_basic_auth)
    else {
        server.log.out(
            Level::Detail,
            "MaNGOSsoap: Client didn't provide login information",
        );
        return http_response(SOAP_HTTP_UNAUTHORIZED, &WWW_AUTHENTICATE, &[]);
    };
    let account = server.store.lookup(&username);
    if account.is_none() {
        server.log.out(
            Level::Detail,
            &format!("MaNGOSsoap: Client used invalid username '{username}'"),
        );
    }
    let decision = decide_soap_auth(Some(&username), Some(&password), account.as_ref());
    let account_id = match decision {
        SoapAuthDecision::Accept { account_id } => account_id,
        SoapAuthDecision::Deny { status } => {
            if status == SOAP_HTTP_FORBIDDEN {
                server.log.out(
                    Level::Detail,
                    &format!("MaNGOSsoap: {username}'s gmlevel is too low"),
                );
            } else {
                server.log.out(
                    Level::Detail,
                    &format!("MaNGOSsoap: invalid password for account '{username}'"),
                );
            }
            let extra = if status == SOAP_HTTP_UNAUTHORIZED {
                WWW_AUTHENTICATE.as_slice()
            } else {
                &[]
            };
            return http_response(status, extra, &[]);
        }
    };
    let body = String::from_utf8_lossy(&request.body);
    let command = extract_soap_command(&body).unwrap_or_default();
    if command.is_empty() {
        let fault = fault_envelope(EMPTY_COMMAND_FAULT_STRING, EMPTY_COMMAND_FAULT_DETAIL);
        return http_response(500, &[], fault.as_bytes());
    }
    server.log.out(
        Level::Debug,
        &format!("MaNGOSsoap: Received command '{command}'"),
    );
    let outcome = render_ra_command(
        &server.table,
        &|entry| {
            server
                .strings
                .get(entry)
                .map_or(String::new(), |text| text.text(0).to_owned())
        },
        account_id,
        security::CONSOLE,
        &command,
    );
    if let Some(gm) = outcome.gm_log {
        // The shared seam tags the RA transport; SOAP is the twin
        // surface, so the audit line names it.
        server.log.out(
            Level::Basic,
            &gm.replace("from RA-connection", "from SOAP-connection"),
        );
    }
    if outcome.success {
        let envelope = success_envelope(&outcome.text);
        http_response(200, &[], envelope.as_bytes())
    } else {
        let fault = fault_envelope(&outcome.text, &outcome.text);
        http_response(500, &[], fault.as_bytes())
    }
}

/// Owned SOAP server state for the accept loop.
#[derive(Clone)]
pub struct SoapServer {
    pub endpoint: SoapEndpoint,
    pub table: Arc<CommandTable>,
    pub strings: Arc<MangosStrings>,
    pub store: Arc<dyn RaAccountLookup>,
    pub log: Arc<Log>,
}

/// Bind and serve SOAP (`Master.cpp:272-279`, `StartSoapThread`):
/// a bind failure is logged and the server continues without SOAP,
/// exactly like the fork's null-thread path.
pub async fn serve_soap(server: SoapServer) {
    let address = SocketAddr::new(server.endpoint.bind_ip, server.endpoint.port);
    let socket = if address.is_ipv4() {
        TcpSocket::new_v4()
    } else {
        TcpSocket::new_v6()
    };
    let listener = socket.and_then(|socket| {
        socket.bind(address)?;
        socket.listen(SOAP_ACCEPT_BACKLOG)
    });
    let listener = match listener {
        Ok(listener) => listener,
        Err(err) => {
            server.log.out(
                Level::Error,
                &format!(
                    "MaNGOSsoap: Couldn't bind to {}:{}: {err}",
                    server.endpoint.bind_ip, server.endpoint.port
                ),
            );
            return;
        }
    };
    server.log.out(
        Level::Minimal,
        &format!(
            "MaNGOSsoap: Bound to http://{}:{}/",
            server.endpoint.bind_ip, server.endpoint.port
        ),
    );
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                tokio::spawn(handle_soap_connection(stream, server.clone()));
            }
            Err(err) => {
                server
                    .log
                    .out(Level::Error, &format!("SOAP accept failed: {err}"));
            }
        }
    }
}

/// One SOAP connection (`SoapThreadBody` + `soap_serve`): a single
/// HTTP request per connection, then close. Timeouts mirror the
/// fork's 5-second recv/send windows.
pub async fn handle_soap_connection(stream: TcpStream, server: SoapServer) {
    let peer = stream
        .peer_addr()
        .map_or_else(|_| String::new(), |addr| addr.to_string());
    let Some((mut stream, raw)) = read_soap_request(stream).await else {
        return;
    };
    let response = respond_to_soap_request(&raw, &server, &peer);
    let _ = tokio::time::timeout(SOAP_IO_TIMEOUT, stream.write_all(&response)).await;
}

/// Bounded read of one HTTP request: headers first, then exactly
/// `Content-Length` body bytes (or the bytes already buffered).
/// `None` on timeout, overflow, or a dead peer; the first tuple
/// element returns the stream for the reply.
async fn read_soap_request(mut stream: TcpStream) -> Option<(TcpStream, Vec<u8>)> {
    let mut buffered = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        if buffered.len() > MAX_SOAP_REQUEST_BYTES {
            return None;
        }
        if let Some(end) = header_end(&buffered) {
            let content_length = declared_content_length(&buffered[..end]);
            if content_length > MAX_SOAP_REQUEST_BYTES {
                return None;
            }
            let total = end + content_length;
            while buffered.len() < total {
                if buffered.len() > MAX_SOAP_REQUEST_BYTES {
                    return None;
                }
                let next = tokio::time::timeout(SOAP_IO_TIMEOUT, stream.read(&mut chunk)).await;
                let Ok(Ok(n)) = next else {
                    return None;
                };
                if n == 0 {
                    return None;
                }
                buffered.extend_from_slice(&chunk[..n]);
            }
            buffered.truncate(total);
            return Some((stream, buffered));
        }
        let next = tokio::time::timeout(SOAP_IO_TIMEOUT, stream.read(&mut chunk)).await;
        let Ok(Ok(n)) = next else {
            return None;
        };
        if n == 0 {
            return None;
        }
        buffered.extend_from_slice(&chunk[..n]);
    }
}

/// End of the HTTP head: index just past `\r\n\r\n` (or `\n\n`).
fn header_end(buffered: &[u8]) -> Option<usize> {
    let text = std::str::from_utf8(buffered).ok()?;
    text.find("\r\n\r\n")
        .map(|pos| pos + 4)
        .or_else(|| text.find("\n\n").map(|pos| pos + 2))
}

/// Declared `Content-Length`, defaulting to 0 like a bodyless POST.
fn declared_content_length(head: &[u8]) -> usize {
    let text = std::str::from_utf8(head).unwrap_or("");
    for line in text.split('\n').skip(1) {
        let line = line.trim_end_matches('\r');
        if let Some((name, value)) = line.split_once(':')
            && name.trim().eq_ignore_ascii_case("content-length")
        {
            return value.trim().parse::<usize>().unwrap_or(0);
        }
    }
    0
}
