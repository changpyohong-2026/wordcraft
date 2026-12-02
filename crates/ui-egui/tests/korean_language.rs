//! The interface language preference (`UiState::language`). Its own test binary: the language
//! the UI is drawn in is process-wide, and other tests' harnesses set it every frame.

use wordcraft_engine::Session;
use wordcraft_ui_egui::{Services, WordApp};

fn harness() -> egui_kittest::Harness<'static, WordApp> {
    let app = WordApp::new(Session::new(wordcraft_doc::Document::new()), Services::default());
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1280.0, 800.0)).with_max_steps(64).build_ui_state(
        |ui, app: &mut WordApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    h.step();
    h
}

#[test]
fn language_preference_is_persisted_and_applied() {
    use wordcraft_ui_egui::{UiState, i18n};
    // Old ui.json files have no `language`: they follow the system locale.
    let old: UiState = serde_json::from_str(r#"{"tab":"Home","dark":false}"#).unwrap();
    assert_eq!(old.language, "auto");
    let ui = UiState { language: "ko".into(), ..Default::default() };
    let back: UiState = serde_json::from_str(&serde_json::to_string(&ui).unwrap()).unwrap();
    assert_eq!(back.language, "ko");
    // Applied each frame by `WordApp::logic`.
    let mut h = harness();
    h.state_mut().ui.language = "ko".into();
    h.step();
    assert_eq!(i18n::current().code(), "ko");
    assert_eq!(i18n::t("Insert"), "삽입");
    assert_eq!(i18n::t_id("insert.table", "Table"), "표");
    h.state_mut().ui.language = "en".into();
    h.step();
    assert_eq!(i18n::t("Insert"), "Insert");
}
