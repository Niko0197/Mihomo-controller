use serde_json::{json, Value};

pub fn status_stub() -> Value {
    json!({
        "success": true,
        "stub": true,
        "disabled": true,
        "message": "Модуль ByeDPI временно отключён (заглушка)",
        "settings": null,
        "presets": []
    })
}

pub fn action_stub() -> Value {
    json!({
        "success": false,
        "stub": true,
        "disabled": true,
        "message": "Модуль ByeDPI временно отключён (заглушка)"
    })
}
