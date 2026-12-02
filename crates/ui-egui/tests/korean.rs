//! Korean: Hangul in the interface fonts, and input method (IME) composition in the document
//! canvas and in a text field, driven headlessly through egui_kittest.
//!
//! The event sequences follow what winit 0.30.13's X11 backend emits for an XIM input method such
//! as fcitx5-hangul: a commit is `Preedit("")` then `Commit(text)`
//! (`platform_impl/linux/x11/event_processor.rs`), and a key the input method passes on after a
//! commit (Space, Enter) arrives as an ordinary key press with its text.

use egui::{Event, ImeEvent, Key};
use wordcraft_doc::StoryRef;
use wordcraft_engine::Session;
use wordcraft_ui_egui::{Services, WordApp};

fn harness() -> egui_kittest::Harness<'static, WordApp> {
    let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), Services::default());
    app.integrated_titlebar = true;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1280.0, 800.0)).with_pixels_per_point(1.0).with_max_steps(64).build_ui_state(
        |ui, app: &mut WordApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    // Fonts go in on the first frame and the window is drawn from the third; the canvas takes the
    // keyboard on the frame after that.
    for _ in 0..6 {
        h.step();
    }
    h
}

fn body(h: &egui_kittest::Harness<'_, WordApp>) -> String {
    h.state().session.doc.plain_text(StoryRef::Body)
}

fn preedit(s: &str) -> Event {
    Event::Ime(ImeEvent::Preedit { text: s.into(), active_range_chars: None })
}

/// The X11 commit pair.
fn commit(h: &egui_kittest::Harness<'_, WordApp>, s: &str) {
    h.event(preedit(""));
    h.event(Event::Ime(ImeEvent::Commit(s.into())));
}

/// A key the input method passes through (Space/Enter after a commit): press, its text, release.
fn key(h: &egui_kittest::Harness<'_, WordApp>, k: Key, text: Option<&str>) {
    h.event(Event::Key { key: k, physical_key: Some(k), pressed: true, repeat: false, modifiers: Default::default() });
    if let Some(t) = text {
        h.event(Event::Text(t.into()));
    }
    h.event(Event::Key { key: k, physical_key: Some(k), pressed: false, repeat: false, modifiers: Default::default() });
}

fn ime_enabled(h: &egui_kittest::Harness<'_, WordApp>) -> bool {
    h.output().platform_output.ime.is_some()
}

/// IME output present and not asking the backend to interrupt the composition (egui-winit turns
/// an interrupt into `set_ime_allowed(false)` + `(true)`, which on X11 recreates the XIM context:
/// winit 0.30.13 `platform_impl/linux/x11/ime/mod.rs` `set_ime_allowed`).
fn ime_steady(h: &egui_kittest::Harness<'_, WordApp>) -> bool {
    h.output().platform_output.ime.as_ref().is_some_and(|i| !i.should_interrupt_composition)
}

#[test]
fn interface_fonts_draw_hangul() {
    let h = harness();
    let found = wordcraft_ui_egui::theme::hangul_ui_font();
    // On a machine without any Korean font there is nothing to check.
    let Some((_, path, family)) = found else {
        eprintln!("no Hangul font installed; skipped");
        return;
    };
    eprintln!("Hangul fallback: {family} from {}", path.display());
    for id in [
        wordcraft_ui_egui::theme::regular(14.0),
        wordcraft_ui_egui::theme::medium(14.0),
        wordcraft_ui_egui::theme::semibold(14.0),
        egui::FontId::monospace(12.0),
    ] {
        // (No spaces: egui reports ' ' as missing in the named families whatever the fonts.)
        assert!(h.ctx.fonts_mut(|f| f.has_glyphs(&id, "한국어홈삽입ㄱㅏ")), "{id:?} lacks Hangul");
    }
}

#[test]
fn preedit_size_is_clamped() {
    use wordcraft_ui_egui::canvas::preedit_font_size;
    assert_eq!(preedit_font_size(20.0), 16.0);
    assert_eq!(preedit_font_size(1638.0 * 132.0 * 5.0), 96.0);
    assert_eq!(preedit_font_size(0.0), 6.0);
    assert_eq!(preedit_font_size(f32::NAN), 12.0);
    assert_eq!(preedit_font_size(f32::INFINITY), 12.0);
}

#[test]
fn hangul_composition_in_the_canvas() {
    let mut h = harness();
    assert!(h.state().canvas.focused, "canvas should have the keyboard");
    assert!(ime_enabled(&h), "IME must be enabled while the canvas has the keyboard");

    // 한글: g k s → ㅎ 하 한; r → commit 한, compose ㄱ; m f → 그 글.
    for p in ["ㅎ", "하", "한"] {
        h.event(preedit(p));
        h.step();
        assert_eq!(h.state().canvas.ime_preedit, p);
        assert!(ime_enabled(&h));
        assert_eq!(body(&h), "", "nothing is inserted while composing");
    }
    commit(&h, "한");
    h.event(preedit("ㄱ"));
    h.step();
    assert_eq!(body(&h), "한");
    assert_eq!(h.state().canvas.ime_preedit, "ㄱ");
    for p in ["그", "글"] {
        h.event(preedit(p));
        h.step();
    }
    // Space: the input method commits 글 and passes the Space on.
    commit(&h, "글");
    key(&h, Key::Space, Some(" "));
    h.step();
    assert_eq!(body(&h), "한글 ");
    assert!(h.state().canvas.focused, "Space must not take the keyboard from the canvas");
    assert!(ime_steady(&h), "Space must not turn the IME off or interrupt it");

    // 가나 (r k s k): 가 → 간 → the ㄴ moves on to the next syllable: commit 가, compose 나.
    // All of it in one frame, as when keys come in faster than frames.
    for p in ["ㄱ", "가", "간"] {
        h.event(preedit(p));
    }
    commit(&h, "가");
    h.event(preedit("나"));
    h.step();
    assert_eq!(body(&h), "한글 가");
    assert_eq!(h.state().canvas.ime_preedit, "나");
    // Enter: commit, then a new paragraph.
    commit(&h, "나");
    key(&h, Key::Enter, None);
    h.step();
    assert_eq!(body(&h), "한글 가나\n");
    assert!(h.state().canvas.focused, "Enter must not take the keyboard from the canvas");
    assert!(ime_steady(&h), "Enter must not turn the IME off or interrupt it");

    // A key arriving while winit still thinks a composition is open comes as a `Commit` of its
    // text: a line break must split the paragraph, not insert a control character.
    commit(&h, "다\r");
    h.step();
    assert_eq!(body(&h), "한글 가나\n다\n");
    // Backspace inside a composition: the input method shrinks it; nothing reaches the document.
    h.event(preedit("ㄹ"));
    h.event(preedit(""));
    h.step();
    assert_eq!(h.state().canvas.ime_preedit, "");
    assert_eq!(body(&h), "한글 가나\n다\n");
    for _ in 0..5 {
        h.step();
        assert!(ime_steady(&h), "IME stays on, uninterrupted, across idle frames");
    }
    // Closing a dialog or Backstage sets `want_focus`; with the canvas already focused that must
    // not interrupt the input method.
    h.state_mut().canvas.want_focus = true;
    h.step();
    assert!(ime_steady(&h), "want_focus on a focused canvas must not interrupt the IME");
}

#[test]
fn hangul_composition_in_a_text_field() {
    let mut h = harness();
    h.state_mut().dialog = Some(wordcraft_ui_egui::dialogs::Dialog::Commands { query: String::new() });
    for _ in 0..3 {
        h.step();
    }
    assert!(ime_enabled(&h), "the search field has the keyboard and the IME");
    let query = |h: &egui_kittest::Harness<'_, WordApp>| match &h.state().dialog {
        Some(wordcraft_ui_egui::dialogs::Dialog::Commands { query }) => query.clone(),
        other => panic!("dialog closed: {other:?}"),
    };
    for p in ["ㅍ", "표"] {
        h.event(preedit(p));
        h.step();
    }
    commit(&h, "표");
    key(&h, Key::Space, Some(" "));
    h.step();
    h.event(preedit("ㅅ"));
    h.event(preedit("사"));
    h.event(preedit("삽"));
    h.step();
    commit(&h, "삽");
    h.step();
    assert_eq!(query(&h), "표 삽");
    // The document is untouched: the text went to the field, not the canvas.
    assert_eq!(body(&h), "");
    for _ in 0..3 {
        h.step();
        assert!(ime_steady(&h), "the focused search box must not interrupt the IME every frame");
    }
}

#[test]
fn document_fallback_covers_hangul() {
    // The document layout picks a face per character the run's font lacks (`FontDb::fallback_for`).
    let Some(face) = wordcraft_fonts::FontDb::global().fallback_for('\u{D55C}', 0) else {
        eprintln!("no Hangul font installed; skipped");
        return;
    };
    eprintln!("document fallback for Hangul: {} {}", face.family, face.style);
    assert!(face.covers('\u{AC00}') && face.covers('\u{3131}'));
}
