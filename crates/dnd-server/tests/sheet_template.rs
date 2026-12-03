//! The DM's fillable PDF character sheet is handed to the player apps.

use dnd_core::World;
use std::sync::{Arc, RwLock};

#[test]
fn the_pdf_sheet_beside_the_content_is_served() {
    let root = std::env::temp_dir().join(format!("dnd-server-test-template-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    let world = Arc::new(RwLock::new(World::new(vec![root.join("content")])));
    let server = dnd_server::start_local(world, 0).unwrap();
    let url = format!("http://127.0.0.1:{}/api/player/sheet-template.pdf", server.addr.port());

    // the DM has none: said so, not an empty file
    match ureq::get(&url).call() {
        Err(ureq::Error::Status(404, _)) => {}
        other => panic!("{other:?}"),
    }
    // put beside the content folder, it is handed out as it is
    std::fs::write(root.join(dnd_core::pdf_sheet::TEMPLATE_FILE), b"%PDF-1.7 a sheet").unwrap();
    let resp = ureq::get(&url).call().unwrap();
    assert_eq!(resp.content_type(), "application/pdf");
    assert_eq!(resp.into_string().unwrap(), "%PDF-1.7 a sheet");
    let _ = std::fs::remove_dir_all(root);
}
