use super::{
    decode_percent_header, optional_header, optional_text_header, raw_body, required_text_header,
};
use crate::utils::errors::LauncherError;
use anyhow::Context as _;

fn headers(pairs: &[(&'static str, &'static str)]) -> tauri::http::HeaderMap {
    let mut map = tauri::http::HeaderMap::new();
    for (name, value) in pairs {
        map.insert(
            *name,
            tauri::http::HeaderValue::from_str(value).expect("значение заголовка"),
        );
    }
    map
}

#[test]
fn decodes_percent_encoded_utf8() {
    assert_eq!(
        decode_percent_header("Hecate%20%C3%84", "Test").expect("декодирование"),
        "Hecate Ä"
    );
}

#[test]
fn rejects_truncated_percent_escape() {
    let error = decode_percent_header("bad%2", "Test").expect_err("обрывок escape");

    assert!(
        error.to_string().contains("Test"),
        "ошибка называет заголовок"
    );
}

#[test]
fn required_header_errors_when_missing() {
    let error =
        required_text_header(&headers(&[]), "Project-Name").expect_err("заголовок обязателен");

    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::InvalidInput(_))
        ),
        "ожидается InvalidInput: {error}"
    );
}

#[test]
fn optional_header_returns_none_when_missing() {
    assert!(optional_text_header(&headers(&[]), "Model-Url")
        .expect("отсутствующий необязательный заголовок")
        .is_none());
}

#[test]
fn optional_header_decodes_value() {
    let value = optional_text_header(
        &headers(&[("Model-Url", "https%3A%2F%2Fexample.com")]),
        "Model-Url",
    )
    .context("чтение заголовка")
    .expect("заголовок присутствует");

    assert_eq!(value.as_deref(), Some("https://example.com"));
}

#[test]
fn raw_body_returns_raw_bytes() {
    let body = tauri::ipc::InvokeBody::Raw(vec![1, 2, 3]);

    assert_eq!(
        raw_body(&body, "Тело должно быть бинарным").expect("raw-тело"),
        vec![1, 2, 3]
    );
}

#[test]
fn raw_body_rejects_json_body_with_provided_message() {
    let body = tauri::ipc::InvokeBody::Json(serde_json::json!({ "data": [1, 2, 3] }));

    let error = raw_body(&body, "Скин должен передаваться бинарным телом запроса")
        .expect_err("JSON-тело должно отклоняться");

    assert!(
        error
            .to_string()
            .contains("Скин должен передаваться бинарным телом запроса"),
        "ошибка сохраняет переданный текст: {error}"
    );
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::InvalidInput(_))
        ),
        "ожидается InvalidInput: {error}"
    );
}

#[test]
fn optional_header_parses_present_value() {
    let value = optional_header(&headers(&[("Model-Id", "42")]), "Model-Id", |raw| {
        raw.parse::<i64>().ok()
    })
    .expect("заголовок присутствует");

    assert_eq!(value, Some(42));
}

#[test]
fn optional_typed_header_returns_none_when_missing() {
    let value = optional_header(&headers(&[]), "Model-Id", |raw| raw.parse::<i64>().ok())
        .expect("отсутствующий заголовок");

    assert_eq!(value, None);
}

#[test]
fn optional_header_rejects_invalid_value() {
    let error = optional_header(&headers(&[("Model-Id", "9x")]), "Model-Id", |raw| {
        raw.parse::<i64>().ok()
    })
    .expect_err("некорректное значение");

    assert!(
        error.to_string().contains("Model-Id"),
        "ошибка называет заголовок: {error}"
    );
    assert!(
        matches!(
            error.downcast_ref::<LauncherError>(),
            Some(LauncherError::InvalidInput(_))
        ),
        "ожидается InvalidInput: {error}"
    );
}
