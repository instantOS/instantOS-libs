use instantos_ipc::{DisplayModes, MonitorInfo, OutputMode};

#[test]
fn monitor_json_preserves_signed_geometry_and_vrr() {
    let json = serde_json::json!({
        "id": 7, "position": 1, "backend_index": 0, "name": "DP-1",
        "width": 1920, "height": 1080, "x": -1920, "y": -100,
        "is_selected": true, "vrr_support": "RequiresModeset",
        "vrr_mode": "auto", "vrr_enabled": false,
        "mirrors": ["HDMI-A-1"], "requested_mirrors": ["HDMI-A-1", "DP-2"]
    });
    let monitor: MonitorInfo = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(monitor.x, -1920);
    let config = bincode::config::standard();
    let bytes = bincode::encode_to_vec(&monitor, config).unwrap();
    let (decoded, consumed): (MonitorInfo, _) = bincode::decode_from_slice(&bytes, config).unwrap();
    assert_eq!(consumed, bytes.len());
    assert_eq!(serde_json::to_value(decoded).unwrap(), json);
}

#[test]
fn modes_use_one_canonical_refresh_field() {
    let json = serde_json::json!({"name": "DP-1", "modes": [{
        "width": 1920, "height": 1080, "refresh_millihertz": 59941
    }]});
    let display: DisplayModes = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(
        display.modes[0],
        "1920x1080@59.9406".parse::<OutputMode>().unwrap()
    );
    let bytes = bincode::encode_to_vec(&display, bincode::config::standard()).unwrap();
    let (decoded, _): (DisplayModes, _) =
        bincode::decode_from_slice(&bytes, bincode::config::standard()).unwrap();
    assert_eq!(serde_json::to_value(decoded).unwrap(), json);
    assert!(
        serde_json::from_str::<OutputMode>(r#"{"width":1920,"height":1080,"refresh_mhz":60000}"#)
            .is_err()
    );
}

#[test]
fn mode_parser_rejects_invalid_geometry_and_refresh() {
    for mode in [
        "0x1080@60",
        "1920x-1@60",
        "2147483648x1080@60",
        "1920x1080@0",
        "1920x1080@NaN",
        "1920x1080@inf",
        "1920x1080@3000000",
    ] {
        assert!(mode.parse::<OutputMode>().is_err(), "{mode}");
    }
}
