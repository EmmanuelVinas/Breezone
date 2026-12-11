//! The name a source gives its device is kept, for when the source does not answer.

use breezone_server::db;

#[tokio::test]
async fn the_last_name_of_a_source_device_is_kept_and_follows_its_source() {
    let dir = std::env::temp_dir().join(format!("breezone-device-names-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let db = db::connect(&dir.join("breezone.db")).await.unwrap();
    let source = db::insert_source(&db, "hue", "Pont", "{}").await.unwrap();
    db::ensure_source_device(&db, source, "hue", "25", "light", "Hue color spot 1").await.unwrap();
    let first = db::list_devices(&db).await.unwrap();
    assert_eq!(first[0].source_name.as_deref(), Some("Hue color spot 1"));

    db::ensure_source_device(&db, source, "hue", "25", "light", "Spot du coin").await.unwrap();
    let renamed = db::list_devices(&db).await.unwrap();
    assert_eq!((renamed.len(), renamed[0].id, renamed[0].source_name.as_deref()), (1, first[0].id, Some("Spot du coin")));
}
