use super::SkinServer;
use super::{base64_encode, normalize_uuid, profile_uuid};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn base64_encodes_known_vectors() {
    assert_eq!(base64_encode(b""), "");
    assert_eq!(base64_encode(b"f"), "Zg==");
    assert_eq!(base64_encode(b"fo"), "Zm8=");
    assert_eq!(base64_encode(b"foo"), "Zm9v");
    assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
    assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
    assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
}

#[test]
fn normalize_uuid_strips_dashes_and_case() {
    assert_eq!(
        normalize_uuid("069A79F4-44E9-4726-A5BE-FCA90E38ABAF"),
        "069a79f444e94726a5befca90e38abaf"
    );
    assert_eq!(
        normalize_uuid("069a79f444e94726a5befca90e38abaf"),
        "069a79f444e94726a5befca90e38abaf"
    );
}

#[test]
fn profile_uuid_parses_route() {
    assert_eq!(
        profile_uuid("/sessionserver/session/minecraft/profile/069a79f444e94726a5befca90e38abaf"),
        Some("069a79f444e94726a5befca90e38abaf".to_string())
    );
    assert_eq!(
        profile_uuid(
            "/sessionserver/session/minecraft/profile/069A79F4-44E9-4726-A5BE-FCA90E38ABAF"
        ),
        Some("069a79f444e94726a5befca90e38abaf".to_string())
    );
    assert_eq!(
        profile_uuid("/sessionserver/session/minecraft/profile/"),
        None
    );
    assert_eq!(profile_uuid("/textures/skin.png"), None);
}

fn send_request(port: u16, path: &str) -> Vec<u8> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .expect("шим должен принимать соединения на 127.0.0.1");
    stream
        .write_all(format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").as_bytes())
        .expect("запрос должен отправиться");
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .expect("ответ должен дочитаться");
    response
}

fn split_response(response: &[u8]) -> (String, Vec<u8>) {
    let head_end = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .expect("в ответе должен быть заголовок");
    (
        String::from_utf8_lossy(&response[..head_end]).to_string(),
        response[head_end + 4..].to_vec(),
    )
}

fn base64_decode(data: &str) -> Vec<u8> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let trimmed: Vec<u8> = data.bytes().filter(|b| *b != b'=').collect();
    let mut result = Vec::new();
    for chunk in trimmed.chunks(4) {
        let index = |b: &u8| ALPHABET.iter().position(|a| a == b).unwrap();
        let packed = (index(&chunk[0]) << 18)
            | (chunk.get(1).map(index).unwrap_or(0) << 12)
            | (chunk.get(2).map(index).unwrap_or(0) << 6)
            | chunk.get(3).map(index).unwrap_or(0);
        result.push((packed >> 16) as u8);
        if chunk.len() > 2 {
            result.push((packed >> 8) as u8);
        }
        if chunk.len() > 3 {
            result.push(packed as u8);
        }
    }
    result
}

fn start_shim(username: &str) -> (super::SkinServer, u16) {
    let server = super::SkinServer::start(
        None,
        "069a79f444e94726a5befca90e38abaf".to_string(),
        username.to_string(),
    )
    .expect("шим должен стартовать");
    let port: u16 = server.url().rsplit(':').next().unwrap().parse().unwrap();
    (server, port)
}

#[test]
fn skin_server_serves_skin_endpoints() {
    let server = SkinServer::start(
        Some((b"png-bytes".to_vec(), Some("slim".to_string()))),
        "069A79F4-44E9-4726-A5BE-FCA90E38ABAF".to_string(),
        "Steve".to_string(),
    )
    .expect("шим должен стартовать");
    assert!(server.url().starts_with("http://127.0.0.1:"));
    let port: u16 = server.url().rsplit(':').next().unwrap().parse().unwrap();

    let (head, body) = split_response(&send_request(port, "/"));
    assert!(head.contains("200 OK"));
    assert!(head.contains("Connection: close"));
    assert!(String::from_utf8_lossy(&body).contains("skinDomains"));

    let profile_path = "/sessionserver/session/minecraft/profile/069a79f444e94726a5befca90e38abaf";
    let (head, body) = split_response(&send_request(port, profile_path));
    assert!(head.contains("200 OK"));
    let profile: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(profile["name"], "Steve");
    assert_eq!(profile["properties"][0]["name"], "textures");
    let texture_payload: serde_json::Value = serde_json::from_slice(&base64_decode(
        profile["properties"][0]["value"].as_str().unwrap(),
    ))
    .unwrap();
    assert_eq!(
        texture_payload["textures"]["SKIN"]["url"],
        format!("{}/textures/skin.png", server.url())
    );
    assert_eq!(
        texture_payload["textures"]["SKIN"]["metadata"]["model"],
        "slim"
    );

    let (head, body) = split_response(&send_request(port, "/textures/skin.png"));
    assert!(head.contains("200 OK"));
    assert!(head.contains("Content-Type: image/png"));
    assert_eq!(body, b"png-bytes");

    let (head, _) = split_response(&send_request(
        port,
        "/sessionserver/session/minecraft/profile/ffffffffffffffffffffffffffffffff",
    ));
    assert!(head.contains("404"));

    server.stop();
}

#[test]
fn skin_server_serves_privileges_and_blocklist() {
    let (server, port) = start_shim("Steve");

    let (head, body) = split_response(&send_request(port, "/privileges"));
    assert!(head.contains("200 OK"));
    let privileges: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        privileges["privileges"]["multiplayerServer"]["enabled"],
        true
    );
    assert_eq!(
        privileges["privileges"]["multiplayerRealms"]["enabled"],
        true
    );
    assert_eq!(privileges["privileges"]["onlineChat"]["enabled"], true);

    let (head, body) = split_response(&send_request(port, "/privacy/blocklist"));
    assert!(head.contains("200 OK"));
    let blocklist: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(blocklist["blocked"], serde_json::json!([]));

    server.stop();
}

#[test]
fn skin_server_without_skin_serves_default_profile() {
    let (server, port) = start_shim("Alex");

    let profile_path = "/sessionserver/session/minecraft/profile/069a79f444e94726a5befca90e38abaf";
    let (head, body) = split_response(&send_request(port, profile_path));
    assert!(head.contains("200 OK"));
    let profile: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(profile["name"], "Alex");
    assert_eq!(profile["properties"], serde_json::json!([]));

    let (head, _) = split_response(&send_request(port, "/textures/skin.png"));
    assert!(head.contains("404"));

    server.stop();
}

fn send_raw(port: u16, payload: &[u8]) -> Vec<u8> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .expect("шим должен принимать соединения на 127.0.0.1");
    stream
        .write_all(payload)
        .expect("запрос должен отправиться");
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .expect("ответ должен дочитаться");
    response
}

#[test]
fn skin_server_closes_without_response_for_non_get() {
    let (server, port) = start_shim("Steve");

    let response = send_raw(
        port,
        b"POST / HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 0\r\n\r\n",
    );

    assert!(
        response.is_empty(),
        "не-GET запрос должен закрываться без ответа: {}",
        String::from_utf8_lossy(&response)
    );

    server.stop();
}

#[test]
fn skin_server_closes_without_response_for_garbage_request() {
    let (server, port) = start_shim("Steve");

    let response = send_raw(port, b"\xff\xfe\x00\x01binary-garbage");

    assert!(
        response.is_empty(),
        "мусорный запрос должен закрываться без ответа: {}",
        String::from_utf8_lossy(&response)
    );

    server.stop();
}

#[test]
fn skin_server_closes_slow_client_within_deadline() {
    let (server, port) = start_shim("Steve");

    let mut stream =
        TcpStream::connect(("127.0.0.1", port)).expect("шим должен принимать соединения");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("клиентский таймаут чтения");
    let mut writer = stream.try_clone().expect("клон сокета для записи");
    let trickler = thread::spawn(move || loop {
        if writer.write_all(b"G").is_err() {
            break;
        }
        thread::sleep(Duration::from_millis(200));
    });
    let started = Instant::now();
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .expect("соединение должно закрыться по дедлайну чтения");
    let elapsed = started.elapsed();
    trickler.join().expect("поток записи должен завершиться");

    assert!(
        response.is_empty(),
        "медленный клиент не должен получать ответ: {}",
        String::from_utf8_lossy(&response)
    );
    assert!(
        elapsed < Duration::from_secs(9),
        "соединение с медленным клиентом не должно удерживаться неограниченно: {elapsed:?}"
    );

    server.stop();
}

#[test]
fn skin_server_closes_connections_over_the_cap() {
    let (server, port) = start_shim("Steve");

    let holders: Vec<TcpStream> = (0..super::MAX_CONNECTIONS)
        .map(|_| TcpStream::connect(("127.0.0.1", port)).expect("держатель должен подключиться"))
        .collect();
    thread::sleep(Duration::from_millis(300));

    let mut extra =
        TcpStream::connect(("127.0.0.1", port)).expect("лишний клиент должен подключиться");
    extra
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("клиентский таймаут чтения");
    extra
        .write_all(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
        .expect("запрос должен отправиться");
    let mut response = Vec::new();
    match extra.read_to_end(&mut response) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => {}
        Err(e) => panic!("сверхлимитное соединение должно закрыться: {e}"),
    }
    assert!(
        response.is_empty(),
        "соединение сверх лимита должно закрываться без ответа: {}",
        String::from_utf8_lossy(&response)
    );

    drop(holders);
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut recovered = false;
    while Instant::now() < deadline {
        let response = send_request(port, "/");
        if String::from_utf8_lossy(&response).contains("200 OK") {
            recovered = true;
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    assert!(
        recovered,
        "шим должен вернуться к работе после снижения нагрузки"
    );

    server.stop();
}
