//! Word-style keyboard shortcuts and the document context menu, driven headlessly through
//! egui_kittest: egui's own Ctrl+Q / Ctrl+= / Ctrl+- / Ctrl+0 handling is off and the keys reach
//! the document commands; Ctrl+wheel zooms the document; clipboard events are routed by their
//! modifiers; shortcuts wait while an input method composes; right-click keeps or moves the
//! selection and offers the core items.
//!
//! Its own test binary: the interface language is process-wide (`korean_language.rs`), and this
//! file pins it to English so menu items can be found by label.

use egui::{Event, ImeEvent, Key, Modifiers, PointerButton, Pos2, ViewportCommand};
use egui_kittest::kittest::Queryable;
use serde_json::json;
use wordcraft_doc::{Pos, StoryRef};
use wordcraft_engine::Session;
use wordcraft_ui_egui::{Services, WordApp};

fn harness() -> egui_kittest::Harness<'static, WordApp> {
    let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), Services::default());
    app.integrated_titlebar = true;
    app.ui.language = "en".into();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1280.0, 800.0)).with_pixels_per_point(1.0).with_max_steps(64).build_ui_state(
        |ui, app: &mut WordApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    for _ in 0..6 {
        h.step();
    }
    assert!(h.state().canvas.focused, "the canvas has the keyboard");
    h
}

fn body(h: &egui_kittest::Harness<'_, WordApp>) -> String {
    h.state().session.doc.plain_text(StoryRef::Body)
}

const CTRL: Modifiers = Modifiers::COMMAND;

fn with(m: Modifiers, shift: bool, alt: bool) -> Modifiers {
    Modifiers { shift, alt, ..m }
}

/// Send events one frame each (as kittest does) and return every viewport command the app sent
/// on those frames.
fn send(h: &mut egui_kittest::Harness<'_, WordApp>, events: Vec<Event>) -> Vec<ViewportCommand> {
    let mut cmds = Vec::new();
    for e in events {
        h.event(e);
        h.step();
        cmds.extend(h.output().viewport_output.values().flat_map(|v| v.commands.clone()));
    }
    h.step();
    cmds
}

/// Press and release a key with modifiers, as egui-winit reports it.
fn press(h: &mut egui_kittest::Harness<'_, WordApp>, m: Modifiers, k: Key) -> Vec<ViewportCommand> {
    send(
        h,
        vec![
            Event::ModifiersChanged(m),
            Event::Key { key: k, physical_key: Some(k), pressed: true, repeat: false, modifiers: m },
            Event::Key { key: k, physical_key: Some(k), pressed: false, repeat: false, modifiers: m },
            Event::ModifiersChanged(Modifiers::NONE),
        ],
    )
}

/// A clipboard event (what egui-winit sends for Ctrl+C/X/V with any extra Shift/Alt).
fn clip(h: &mut egui_kittest::Harness<'_, WordApp>, m: Modifiers, e: Event) {
    send(h, vec![Event::ModifiersChanged(m), e, Event::ModifiersChanged(Modifiers::NONE)]);
}

fn typed(h: &mut egui_kittest::Harness<'_, WordApp>, s: &str) {
    send(h, vec![Event::Text(s.into())]);
}

fn run(h: &mut egui_kittest::Harness<'_, WordApp>, id: &str, p: serde_json::Value) {
    h.state_mut().run(id, p).unwrap();
    h.step();
}

fn state_flag(h: &egui_kittest::Harness<'_, WordApp>, k: &str) -> bool {
    let st = wordcraft_engine::cmd::format::state(&h.state().session);
    st.get(k).and_then(serde_json::Value::as_bool).unwrap_or(false)
}

fn last(h: &egui_kittest::Harness<'_, WordApp>) -> String {
    h.state().session.last_command.as_ref().map(|(id, _)| id.clone()).unwrap_or_default()
}

/// Screen point of a document position (the middle of the caret there).
fn screen(h: &mut egui_kittest::Harness<'_, WordApp>, pos: &Pos) -> Pos2 {
    let app = h.state_mut();
    let c = app.session.layout().caret_on(pos, 0).unwrap();
    let pr = app.canvas.page_rects[c.page];
    let s = app.canvas.scale;
    Pos2::new(pr.min.x + c.x * s, pr.min.y + (c.top + c.height / 2.0) * s)
}

fn right_click(h: &mut egui_kittest::Harness<'_, WordApp>, at: Pos2) {
    send(
        h,
        vec![
            Event::PointerMoved(at),
            Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE },
            Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE },
        ],
    );
}

fn body_pos(h: &egui_kittest::Harness<'_, WordApp>, off: usize) -> Pos {
    Pos { off, ..h.state().session.sel.focus.clone() }
}

#[test]
fn ctrl_q_does_not_close_and_zoom_keys_zoom_the_document() {
    let mut h = harness();
    typed(&mut h, "Hello");
    let cmds = press(&mut h, CTRL, Key::Q);
    assert!(!cmds.iter().any(|c| matches!(c, ViewportCommand::Close)), "Ctrl+Q sent Close: {cmds:?}");
    let cmds = press(&mut h, with(CTRL, true, false), Key::Q);
    assert!(!cmds.iter().any(|c| matches!(c, ViewportCommand::Close)), "Ctrl+Shift+Q sent Close");
    assert_eq!(body(&h), "Hello");

    let z0 = h.state().session.view.zoom;
    press(&mut h, CTRL, Key::Equals);
    let z1 = h.state().session.view.zoom;
    assert!((z1 - (z0 + 0.1)).abs() < 1e-3, "Ctrl+= zooms the document in: {z0} -> {z1}");
    assert_eq!(h.ctx.zoom_factor(), 1.0, "the interface keeps its scale");
    // Numpad + (logical Plus without Shift) zooms in too.
    press(&mut h, CTRL, Key::Plus);
    assert!(h.state().session.view.zoom > z1 + 0.05);
    press(&mut h, CTRL, Key::Minus);
    press(&mut h, CTRL, Key::Minus);
    assert!((h.state().session.view.zoom - z0).abs() < 1e-3);
    press(&mut h, CTRL, Key::Minus);
    assert!(h.state().session.view.zoom < z0);
    press(&mut h, CTRL, Key::Num0);
    assert!((h.state().session.view.zoom - 1.0).abs() < 1e-3, "Ctrl+0 = 100%");
    assert_eq!(h.ctx.zoom_factor(), 1.0);
    assert_eq!(body(&h), "Hello", "no hyphen or subscript side effect");
}

#[test]
fn ctrl_wheel_zooms_the_document() {
    let mut h = harness();
    let z0 = h.state().session.view.zoom;
    let at = h.state().canvas.canvas_rect.unwrap().center();
    send(
        &mut h,
        vec![
            Event::PointerMoved(at),
            Event::ModifiersChanged(CTRL),
            Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, 3.0), phase: egui::TouchPhase::Move, modifiers: CTRL },
        ],
    );
    for _ in 0..20 {
        h.step();
    }
    let z1 = h.state().session.view.zoom;
    assert!(z1 > z0 + 0.01, "Ctrl+wheel up zooms in: {z0} -> {z1}");
    assert_eq!(h.ctx.zoom_factor(), 1.0);
}

#[test]
fn clipboard_events_follow_their_modifiers() {
    let mut h = harness();
    typed(&mut h, "Bold");
    press(&mut h, CTRL, Key::A);
    press(&mut h, CTRL, Key::B);
    clip(&mut h, CTRL, Event::Copy);
    assert!(h.state().session.clipboard.is_some());
    // Ctrl+Shift+C copies formatting (the Format Painter), not text.
    h.state_mut().session.clipboard_text.clear();
    clip(&mut h, with(CTRL, true, false), Event::Copy);
    assert!(h.state().session.painter.is_some(), "Ctrl+Shift+C picks up formatting");
    assert!(h.state().session.clipboard_text.is_empty());
    h.state_mut().session.painter = None;
    run(&mut h, "select.collapse", json!({"end": true}));
    run(&mut h, "text.insert", json!({"text": " "}));
    run(&mut h, "format.bold", json!({"value": false}));
    // Ctrl+V keeps the source formatting (our own copy: bold).
    clip(&mut h, CTRL, Event::Paste("Bold".into()));
    assert_eq!(body(&h), "Bold Bold");
    run(&mut h, "caret.left", json!({"extend": true}));
    assert!(state_flag(&h, "bold"), "Ctrl+V pasted bold text");
    run(&mut h, "select.collapse", json!({"end": true}));
    run(&mut h, "text.insert", json!({"text": " "}));
    // Ctrl+Shift+V keeps text only.
    clip(&mut h, with(CTRL, true, false), Event::Paste("Bold".into()));
    assert_eq!(body(&h), "Bold Bold Bold");
    // Text only: the pasted text takes the formatting at the caret, not the copy's.
    assert_eq!(last(&h), "edit.pasteText");
}

#[test]
fn dialog_and_repeat_shortcuts() {
    let mut h = harness();
    typed(&mut h, "ab");
    let undo_steps = h.state().session.undo_labels().len();
    h.state_mut().session.dirty = false;
    press(&mut h, CTRL, Key::H);
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name()), Some("replace"), "Ctrl+H opens Replace");
    assert!(!h.state().session.dirty, "opening Replace is not an edit");
    assert_eq!(h.state().session.undo_labels().len(), undo_steps, "no undo step for Ctrl+H");
    assert_eq!(last(&h), "text.insert", "F4 still repeats the typing");
    h.state_mut().dialog = None;
    h.state_mut().canvas.want_focus = true;
    h.step();
    h.step();
    press(&mut h, CTRL, Key::G);
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name()), Some("goto"), "Ctrl+G opens Go To");
    h.state_mut().dialog = None;
    h.state_mut().canvas.want_focus = true;
    h.step();
    h.step();
    h.state_mut().status_msg = None;
    press(&mut h, with(CTRL, true, false), Key::F);
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name()), Some("font"), "Ctrl+Shift+F opens Font");
    assert!(h.state().status_msg.is_none(), "no params error: {:?}", h.state().status_msg);
    h.state_mut().dialog = None;
    h.state_mut().canvas.want_focus = true;
    h.step();
    h.step();
    assert!(h.state().canvas.focused);
    typed(&mut h, "c");
    press(&mut h, Modifiers::NONE, Key::F4);
    assert_eq!(body(&h), "abcc", "F4 repeats the last typing");
}

#[test]
fn core_word_shortcuts_reach_their_commands() {
    let mut h = harness();
    typed(&mut h, "one two");
    press(&mut h, CTRL, Key::A);
    assert!(!h.state().session.sel.is_collapsed(), "Ctrl+A");
    for (k, flag) in [(Key::B, "bold"), (Key::I, "italic"), (Key::U, "underline")] {
        press(&mut h, CTRL, k);
        assert!(state_flag(&h, flag), "Ctrl+{k:?} sets {flag}");
    }
    for (k, id) in [(Key::E, "para.alignCenter"), (Key::L, "para.alignLeft"), (Key::R, "para.alignRight"), (Key::J, "para.justify")] {
        press(&mut h, CTRL, k);
        assert_eq!(last(&h), id, "Ctrl+{k:?}");
    }
    let size = |h: &egui_kittest::Harness<'_, WordApp>| {
        wordcraft_engine::cmd::format::state(&h.state().session).get("size").and_then(serde_json::Value::as_f64).unwrap_or(0.0)
    };
    let s0 = size(&h);
    press(&mut h, CTRL, Key::CloseBracket);
    assert!((size(&h) - (s0 + 1.0)).abs() < 1e-3, "Ctrl+] grows by 1 pt");
    press(&mut h, CTRL, Key::OpenBracket);
    assert!((size(&h) - s0).abs() < 1e-3, "Ctrl+[ shrinks by 1 pt");
    press(&mut h, CTRL, Key::End);
    assert_eq!(h.state().session.sel.focus.off, 7, "Ctrl+End");
    assert!(h.state().session.sel.is_collapsed());
    press(&mut h, CTRL, Key::Home);
    assert_eq!(h.state().session.sel.focus.off, 0, "Ctrl+Home");
    press(&mut h, CTRL, Key::ArrowRight);
    assert_eq!(h.state().session.sel.focus.off, 4, "Ctrl+Right to the next word");
    press(&mut h, CTRL, Key::ArrowLeft);
    assert_eq!(h.state().session.sel.focus.off, 0, "Ctrl+Left");
    press(&mut h, CTRL, Key::Delete);
    assert_eq!(body(&h), "two", "Ctrl+Delete deletes a word");
    press(&mut h, CTRL, Key::End);
    press(&mut h, CTRL, Key::Backspace);
    assert_eq!(body(&h), "", "Ctrl+Backspace deletes a word");
    press(&mut h, CTRL, Key::Z);
    assert_eq!(body(&h), "two", "Ctrl+Z");
    press(&mut h, CTRL, Key::Y);
    assert_eq!(body(&h), "", "Ctrl+Y");
    typed(&mut h, "x");
    press(&mut h, Modifiers::SHIFT, Key::Enter);
    assert_eq!(last(&h), "text.lineBreak", "Shift+Enter");
    press(&mut h, CTRL, Key::Enter);
    assert_eq!(last(&h), "text.pageBreak", "Ctrl+Enter");
    // Superscript stays on Ctrl+Shift+= (arrives as Plus with Shift), subscript is Ctrl+Shift+-.
    press(&mut h, with(CTRL, true, false), Key::Plus);
    assert_eq!(last(&h), "format.superscript");
    press(&mut h, with(CTRL, true, false), Key::Minus);
    assert_eq!(last(&h), "format.subscript");
}

#[test]
fn shortcut_labels_say_ctrl_off_macos() {
    let h = harness();
    let app = h.state();
    if cfg!(target_os = "macos") {
        return;
    }
    assert_eq!(wordcraft_ui_egui::widgets::shortcut_text(app, "format.bold"), "Ctrl+B");
    assert_eq!(wordcraft_ui_egui::widgets::shortcut_text(app, "edit.pasteText"), "Ctrl+Shift+V");
    assert_eq!(wordcraft_ui_egui::widgets::shortcut_text(app, "edit.goto"), "Ctrl+G");
    assert_eq!(wordcraft_ui_egui::widgets::shortcut_text(app, "view.zoomIn"), "Ctrl+=");
}

#[test]
fn shortcuts_wait_while_the_input_method_composes() {
    let mut h = harness();
    typed(&mut h, "a");
    send(&mut h, vec![Event::Ime(ImeEvent::Preedit { text: "가".into(), active_range_chars: None })]);
    press(&mut h, CTRL, Key::B);
    clip(&mut h, CTRL, Event::Paste("zz".into()));
    assert!(!state_flag(&h, "bold"), "Ctrl+B during composition does nothing");
    assert_eq!(h.state().canvas.ime_preedit, "가", "the composition is intact");
    assert_eq!(body(&h), "a");
    send(&mut h, vec![Event::Ime(ImeEvent::Preedit { text: String::new(), active_range_chars: None }), Event::Ime(ImeEvent::Commit("가".into()))]);
    assert_eq!(body(&h), "a가");
    press(&mut h, CTRL, Key::B);
    assert!(state_flag(&h, "bold"), "Ctrl+B after the commit works");
}

#[test]
fn right_click_keeps_a_selection_it_lands_in_and_moves_the_caret_otherwise() {
    let mut h = harness();
    typed(&mut h, "Hello wonderful world");
    // Select "wonderful" and right-click inside it: the selection stays.
    let a = body_pos(&h, 6);
    let b = body_pos(&h, 15);
    h.state_mut().session.sel = wordcraft_engine::Selection { anchor: a.clone(), focus: b.clone() };
    h.step();
    let q = body_pos(&h, 10);
    let inside = screen(&mut h, &q);
    right_click(&mut h, inside);
    let (x, y) = h.state().session.sel.ordered();
    assert_eq!((x.off, y.off), (6, 15), "right-click inside the selection keeps it");
    // Core items.
    for label in [
        "Cut",
        "Copy",
        "Keep Source Formatting",
        "Merge Formatting",
        "Keep Text Only",
        "Font…",
        "Paragraph…",
        "Bullets",
        "Numbering",
        "Link…",
        "New Comment",
    ] {
        assert!(h.query_by_label_contains(label).is_some(), "context menu lacks {label}");
    }
    assert!(h.query_by_label_contains("Wrap Text").is_none(), "no picture items for text");
    // Cut puts the text on the system clipboard too (Paste Options read it back).
    let r = h.get_by_label_contains("Cut").rect();
    let at = r.center();
    let mut copied = Vec::new();
    for e in [
        Event::PointerMoved(at),
        Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ] {
        h.event(e);
        h.step();
        copied.extend(h.output().platform_output.commands.iter().filter_map(|c| match c {
            egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        }));
    }
    assert_eq!(copied, vec!["wonderful".to_string()], "menu Cut copies to the system clipboard");
    assert_eq!(body(&h), "Hello  world");
    press(&mut h, CTRL, Key::Z);
    assert_eq!(body(&h), "Hello wonderful world");
    let (a, b) = (body_pos(&h, 6), body_pos(&h, 15));
    h.state_mut().session.sel = wordcraft_engine::Selection { anchor: a, focus: b };
    h.step();
    right_click(&mut h, inside);
    // Keep Text Only asks for the system clipboard; its text arrives as a Paste event.
    h.get_by_label_contains("Keep Text Only").click();
    h.step();
    h.step();
    assert_eq!(h.state().canvas.paste_as.map(|(id, _)| id), Some("edit.pasteText"));
    send(&mut h, vec![Event::Paste("great".into())]);
    assert_eq!(body(&h), "Hello great world");
    assert_eq!(last(&h), "edit.pasteText");
    // Right-click outside the selection moves the caret there.
    let a = body_pos(&h, 0);
    let b = body_pos(&h, 5);
    h.state_mut().session.sel = wordcraft_engine::Selection { anchor: a, focus: b };
    h.step();
    let q = body_pos(&h, 14);
    let outside = screen(&mut h, &q);
    send(&mut h, vec![Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    right_click(&mut h, outside);
    assert!(h.state().session.sel.is_collapsed(), "right-click outside the selection collapses it");
    let off = h.state().session.sel.focus.off;
    assert!((12..=16).contains(&off), "caret moved to the click: {off}");
}

#[test]
fn context_menu_offers_table_link_and_picture_items() {
    let mut h = harness();
    // A link.
    typed(&mut h, "site ");
    run(&mut h, "select.all", json!({}));
    run(&mut h, "insert.link", json!({"url": "https://example.org"}));
    run(&mut h, "caret.docStart", json!({}));
    let q = body_pos(&h, 2);
    let p = screen(&mut h, &q);
    right_click(&mut h, p);
    for label in ["Edit Link…", "Open Link", "Remove Link"] {
        assert!(h.query_by_label_contains(label).is_some(), "link menu lacks {label}");
    }
    h.get_by_label_contains("Remove Link").click();
    h.step();
    run(&mut h, "caret.docStart", json!({}));
    assert!(h.state().session.doc.para_at(&body_pos(&h, 1)).and_then(|p| p.props_of_char(1).link.clone()).is_none(), "link removed");

    // A table.
    run(&mut h, "caret.docEnd", json!({}));
    run(&mut h, "text.newParagraph", json!({}));
    run(&mut h, "insert.table", json!({"rows": 2, "cols": 2}));
    assert!(h.state().session.sel.focus.path.cell().is_some());
    run(&mut h, "text.insert", json!({"text": "cell"}));
    let cell = h.state().session.sel.focus.clone();
    let p = screen(&mut h, &Pos { off: 2, ..cell });
    right_click(&mut h, p);
    assert!(h.state().session.sel.focus.path.cell().is_some(), "caret in the cell");
    for label in ["Insert", "Delete", "Merge Cells", "Split Cells", "Select Table"] {
        assert!(h.query_by_label_contains(label).is_some(), "table menu lacks {label}");
    }
    send(&mut h, vec![Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);

    // A shape: the caret beside it selects it.
    let mut h = harness();
    run(&mut h, "insert.shape", json!({"kind": "rectangle", "width": 72, "height": 36}));
    assert!(wordcraft_engine::cmd::objects::selected(&h.state().session).is_some());
    let caret = h.state().session.sel.focus.clone();
    let p = screen(&mut h, &caret);
    right_click(&mut h, Pos2::new(p.x - 4.0, p.y));
    assert!(wordcraft_engine::cmd::objects::selected(&h.state().session).is_some(), "right-click beside the shape keeps it selected");
    assert!(h.query_by_label_contains("Wrap Text").is_some(), "picture menu lacks Wrap Text");
}
