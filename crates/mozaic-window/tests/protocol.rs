use mozaic_window::{Key, KeyName, KeyPress, Mods, ToDaemon, ToWindow, Watch};
use serde_json::json;

#[test]
fn a_watch_is_tagged_and_carries_its_query_as_json_text() {
    let watch = ToDaemon::Watch(Watch {
        id: 7,
        strm: "terminal:1".into(),
        query: "mozaic:terminal/last-blocks".into(),
        args: json!({"count": 50}).to_string(),
    });
    assert_eq!(
        serde_json::to_value(&watch).unwrap(),
        json!({
            "_tag": "watch",
            "id": 7,
            "strm": "terminal:1",
            "query": "mozaic:terminal/last-blocks",
            "args": "{\"count\":50}",
        })
    );
}

#[test]
fn a_key_press_reads_back_from_its_json() {
    let pressed: ToDaemon = serde_json::from_value(json!({
        "_tag": "key",
        "strm": "terminal:1",
        "key": {"_tag": "named", "value": "pageUp"},
        "mods": {"shift": false, "alt": false, "ctrl": true},
    }))
    .unwrap();
    assert_eq!(
        pressed,
        ToDaemon::Key(KeyPress {
            strm: "terminal:1".into(),
            key: Key::Named {
                value: KeyName::PageUp
            },
            mods: Mods {
                shift: false,
                alt: false,
                ctrl: true,
            },
        })
    );
}

#[test]
fn an_unknown_message_is_refused() {
    assert!(serde_json::from_value::<ToWindow>(json!({"_tag": "surprise"})).is_err());
}
