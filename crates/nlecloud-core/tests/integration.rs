use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use nlecloud_core::prelude::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// 启动轻量真实本地 HTTP 服务器，每次请求调用自定义处理器返回 `(status_line, json_body)`
async fn spawn_mock_server<F>(handler: F) -> String
where
    F: Fn(String, usize) -> (String, String) + Send + Sync + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let counter = Arc::new(AtomicUsize::new(0));
    let handler = Arc::new(handler);

    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let idx = counter.fetch_add(1, Ordering::SeqCst);
            let handler = Arc::clone(&handler);
            tokio::spawn(async move {
                let mut buf = vec![0_u8; 8192];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let raw_req = String::from_utf8_lossy(&buf[..n]).to_string();
                let (status_line, body) = handler(raw_req, idx);
                let resp = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
                let _ = stream.shutdown().await;
            });
        }
    });

    format!("http://{addr}")
}

fn test_config(base_url: String) -> NleConfig {
    NleConfig {
        api: ApiConfig {
            base_url,
            timeout_ms: 2_000,
            max_retries: 2,
        },
        auth: AuthConfig {
            account: "tester".into(),
            password: "secret".into(),
            access_token: String::new(),
        },
    }
}

#[test]
fn validation_rejects_invalid_inputs_and_redacts_token() {
    assert!(ProjectId::new(0).is_err());
    assert!(DeviceId::new(-5).is_err());
    assert!(ApiTag::new("   ").is_err());

    let tok = AccessToken::new("super_secret_token_12345").unwrap();
    let debug_str = format!("{tok:?}");
    assert!(!debug_str.contains("super_secret"));
    assert!(debug_str.contains("len="));

    let bad_api = ApiConfig {
        base_url: "ftp://invalid".into(),
        timeout_ms: 5_000,
        max_retries: 1,
    };
    assert!(bad_api.validate().is_err());

    let bad_toml = "[api]\nunknown_key = 123\n";
    let parsed: Result<NleConfig, _> = toml::from_str(bad_toml);
    assert!(parsed.is_err());

    assert_eq!(SensorValue::parse_literal("true"), SensorValue::Bool(true));
    assert_eq!(SensorValue::parse_literal("42"), SensorValue::Int(42));
    assert_eq!(SensorValue::parse_literal("23.5"), SensorValue::Float(23.5));
    assert_eq!(
        SensorValue::parse_literal("open"),
        SensorValue::Text("open".into())
    );
}

#[tokio::test]
async fn end_to_end_login_devices_sensors_and_cmd() {
    let base_url = spawn_mock_server(|req, _| {
        if req.starts_with("POST /users/login ") {
            return (
                "200 OK".into(),
                r#"{"Status":0,"StatusCode":0,"Msg":"ok","ResultObj":{"UserID":7,"UserName":"lilyco","AccessToken":"tok_abc"}}"#.into(),
            );
        }
        if req.starts_with("GET /devices/datas?devIds=101%2C102 ")
            || req.starts_with("GET /devices/datas?devIds=101,102 ")
        {
            assert!(req.contains("accesstoken: tok_abc") || req.contains("AccessToken: tok_abc"));
            return (
                "200 OK".into(),
                r#"{"Status":0,"StatusCode":0,"Msg":null,"ResultObj":[{"DeviceID":101,"Name":"温湿度节点","Datas":[{"ApiTag":"temp","Value":26.5,"RecordTime":"2026-12-01 18:00:00"}]}]}"#.into(),
            );
        }
        if req.starts_with("POST /Cmds?deviceId=101&apiTag=relay ") {
            assert!(req.ends_with('1'));
            return (
                "200 OK".into(),
                r#"{"Status":0,"StatusCode":0,"Msg":"sent","ResultObj":null}"#.into(),
            );
        }
        (
            "404 Not Found".into(),
            r#"{"Status":1,"StatusCode":404,"Msg":"unknown route"}"#.into(),
        )
    })
    .await;

    let client = NleClient::new(test_config(base_url)).unwrap();
    let login = client.login("tester", "secret").await.unwrap();
    assert_eq!(login.user_name, "lilyco");
    assert_eq!(login.access_token.as_str(), "tok_abc");

    let ids = vec![DeviceId::new(101).unwrap(), DeviceId::new(102).unwrap()];
    let latest = client.get_devices_latest_data(&ids).await.unwrap();
    assert_eq!(latest.len(), 1);
    assert_eq!(latest[0].datas[0].value, SensorValue::Float(26.5));

    let receipt = client
        .send_command(
            DeviceId::new(101).unwrap(),
            &ApiTag::new("relay").unwrap(),
            &SensorValue::Int(1),
        )
        .await
        .unwrap();
    assert_eq!(receipt.status_code, 0);
}

#[tokio::test]
async fn auto_refreshes_expired_token_on_401() {
    let base_url = spawn_mock_server(|req, _| {
        if req.starts_with("POST /users/login ") {
            return (
                "200 OK".into(),
                r#"{"Status":0,"StatusCode":0,"ResultObj":{"UserID":1,"UserName":"u","AccessToken":"fresh_tok"}}"#.into(),
            );
        }
        if req.contains("stale_tok") {
            return (
                "401 Unauthorized".into(),
                r#"{"Status":1,"StatusCode":401,"Msg":"Token expired"}"#.into(),
            );
        }
        if req.contains("fresh_tok") {
            return (
                "200 OK".into(),
                r#"{"Status":0,"StatusCode":0,"ResultObj":{"ProjectID":9,"Name":"智慧农业"}}"#.into(),
            );
        }
        ("500 Internal Server Error".into(), "{}".into())
    })
    .await;

    let mut cfg = test_config(base_url);
    cfg.auth.access_token = "stale_tok".into();
    let client = NleClient::new(cfg).unwrap();

    let proj = client
        .get_project(ProjectId::new(9).unwrap())
        .await
        .unwrap();
    assert_eq!(proj.project_id, 9);
    assert_eq!(proj.name, "智慧农业");
    assert_eq!(client.cached_token().await.unwrap().as_str(), "fresh_tok");
}

#[tokio::test]
async fn retries_transient_503_and_surfaces_business_error() {
    let base_url = spawn_mock_server(|req, idx| {
        if req.starts_with("GET /devices/status") {
            if idx == 0 {
                return ("503 Service Unavailable".into(), "upstream busy".into());
            }
            return (
                "200 OK".into(),
                r#"{"Status":0,"StatusCode":0,"ResultObj":[{"DeviceID":5,"Name":"网关","IsOnline":true}]}"#.into(),
            );
        }
        (
            "200 OK".into(),
            r#"{"Status":1,"StatusCode":4002,"Msg":"设备不存在"}"#.into(),
        )
    })
    .await;

    let mut cfg = test_config(base_url);
    cfg.auth.access_token = "ok_tok".into();
    let client = NleClient::new(cfg).unwrap();

    let status = client
        .get_devices_status(&[DeviceId::new(5).unwrap()])
        .await
        .unwrap();
    assert!(status[0].is_online);

    let err = client
        .get_device(DeviceId::new(999).unwrap())
        .await
        .unwrap_err();
    match err {
        NleError::Api {
            status: 1,
            status_code: 4002,
            message,
        } => assert!(message.contains("设备不存在")),
        other => panic!("expected NleError::Api, got {other:?}"),
    }
}

#[tokio::test]
async fn full_crud_and_grouped_data_parity_coverage() {
    let base_url = spawn_mock_server(|req, _| {
        if req.starts_with("POST /devices ") {
            return (
                "200 OK".into(),
                r#"{"Status":0,"StatusCode":0,"ResultObj":2001}"#.into(),
            );
        }
        if req.starts_with("PUT /devices/2001 ") || req.starts_with("DELETE /devices/2001 ") {
            return (
                "200 OK".into(),
                r#"{"Status":0,"StatusCode":0,"Msg":"ok","ResultObj":null}"#.into(),
            );
        }
        if req.starts_with("POST /devices/2001/sensors ") {
            return (
                "200 OK".into(),
                r#"{"Status":0,"StatusCode":0,"ResultObj":3001}"#.into(),
            );
        }
        if req.starts_with("PUT /devices/2001/sensors/cam1 ")
            || req.starts_with("DELETE /devices/2001/sensors/cam1 ")
            || req.starts_with("POST /devices/2001/datas ")
        {
            return (
                "200 OK".into(),
                r#"{"Status":0,"StatusCode":0,"Msg":"ok","ResultObj":null}"#.into(),
            );
        }
        if req.starts_with("GET /devices/2001/sensors/cam1 ") {
            return (
                "200 OK".into(),
                r#"{"Status":0,"StatusCode":0,"ResultObj":{"ApiTag":"cam1","Name":"高清摄像头","Groups":3,"HttpIp":"192.168.1.50","HttpPort":8080}}"#.into(),
            );
        }
        if req.starts_with("GET /devices/2001/datas/grouping?") {
            assert!(req.contains("GroupBy=2"));
            assert!(req.contains("Func=AVG"));
            return (
                "200 OK".into(),
                r#"{"Status":0,"StatusCode":0,"ResultObj":{"Count":0,"DeviceId":2001,"DataPoints":null,"PageCount":1,"PageIndex":1,"RecordCount":0}}"#.into(),
            );
        }
        (
            "404 Not Found".into(),
            format!(
                r#"{{"Status":1,"StatusCode":404,"Msg":"unmatched: {}"}}"#,
                req.lines().next().unwrap_or("")
            ),
        )
    })
    .await;

    let mut cfg = test_config(base_url);
    cfg.auth.access_token = "ok_tok".into();
    let client = NleClient::new(cfg).unwrap();

    let dev_payload = DeviceUpsert {
        name: "测试网关".into(),
        tag: "gw_01".into(),
        protocol: 1,
        is_trans: false,
        project_id_or_tag: "1472244".into(),
        coordinate: None,
        device_img: None,
        is_share: false,
    };
    let created_id = client.add_device(&dev_payload).await.unwrap();
    assert_eq!(created_id, 2001);

    let did = DeviceId::new(created_id).unwrap();
    assert_eq!(
        client
            .update_device(did, &dev_payload)
            .await
            .unwrap()
            .status_code,
        0
    );

    let cam_payload = SensorUpsert::Camera(CameraCreatePayload {
        name: "高清摄像头".into(),
        api_tag: "cam1".into(),
        trans_type: 0,
        data_type: 5,
        type_attrs: None,
        http_ip: "192.168.1.50".into(),
        http_port: 8080,
        user_name: "admin".into(),
        password: "pwd".into(),
    });
    assert_eq!(client.add_sensor(did, &cam_payload).await.unwrap(), 3001);

    let tag = ApiTag::new("cam1").unwrap();
    let cam_info = client.get_sensor(did, &tag).await.unwrap();
    assert_eq!(cam_info.http_ip.as_deref(), Some("192.168.1.50"));
    assert_eq!(cam_info.http_port, Some(8080));

    assert_eq!(
        client
            .update_sensor(did, &tag, &cam_payload)
            .await
            .unwrap()
            .status_code,
        0
    );

    let batch = SensorUploadBatch {
        datas_dto: vec![SensorSeries {
            api_tag: "temp".into(),
            point_dto: vec![SensorDataPoint {
                value: SensorValue::Float(24.5),
                record_time: None,
            }],
        }],
    };
    assert_eq!(
        client
            .upload_sensor_data(did, &batch)
            .await
            .unwrap()
            .status_code,
        0
    );

    let grouped = client
        .query_grouped_sensor_data(&GroupedDataQuery {
            device_id: did,
            api_tags: Some("temp".into()),
            options: GroupOptions {
                group_by: 2,
                func: Some("AVG".into()),
                time_range: None,
            },
        })
        .await
        .unwrap();
    assert!(grouped.data_points.is_empty());

    assert_eq!(
        client.delete_sensor(did, &tag).await.unwrap().status_code,
        0
    );
    assert_eq!(client.delete_device(did).await.unwrap().status_code, 0);
}
