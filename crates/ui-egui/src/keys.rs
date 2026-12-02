//! Keyboard: typing, editing keys and command shortcuts (from the registry's `shortcut` fields).

use egui::{Key, Modifiers};
use serde_json::{Value, json};

use crate::WordApp;

/// The registry's name for a key.
pub fn key_name(k: Key) -> Option<&'static str> {
    Some(match k {
        Key::ArrowLeft => "Left",
        Key::ArrowRight => "Right",
        Key::ArrowUp => "Up",
        Key::ArrowDown => "Down",
        Key::Home => "Home",
        Key::End => "End",
        Key::PageUp => "PageUp",
        Key::PageDown => "PageDown",
        Key::Enter => "Enter",
        Key::Tab => "Tab",
        Key::Backspace => "Backspace",
        Key::Delete => "Delete",
        Key::Escape => "Escape",
        Key::Space => "Space",
        Key::Equals | Key::Plus => "=",
        Key::Minus => "-",
        Key::Period => ".",
        Key::Comma => ",",
        Key::OpenBracket => "[",
        Key::CloseBracket => "]",
        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num5 => "5",
        Key::Num8 => "8",
        Key::Num9 => "9",
        Key::F3 => "F3",
        Key::F4 => "F4",
        Key::F5 => "F5",
        Key::F7 => "F7",
        Key::F8 => "F8",
        Key::F9 => "F9",
        Key::F12 => "F12",
        Key::A => "A",
        Key::B => "B",
        Key::C => "C",
        Key::D => "D",
        Key::E => "E",
        Key::F => "F",
        Key::G => "G",
        Key::H => "H",
        Key::I => "I",
        Key::J => "J",
        Key::K => "K",
        Key::L => "L",
        Key::M => "M",
        Key::N => "N",
        Key::O => "O",
        Key::P => "P",
        Key::R => "R",
        Key::S => "S",
        Key::T => "T",
        Key::U => "U",
        Key::V => "V",
        Key::W => "W",
        Key::X => "X",
        Key::Y => "Y",
        Key::Z => "Z",
        _ => return None,
    })
}

fn combo(m: Modifiers, key: &str, with_shift: bool) -> String {
    let mut s = String::new();
    if m.command {
        s.push_str("Mod+");
    }
    if m.ctrl && !m.command {
        s.push_str("Ctrl+");
    }
    if m.mac_cmd && m.ctrl {
        s.push_str("Ctrl+");
    }
    if m.alt {
        s.push_str("Alt+");
    }
    if m.shift && with_shift {
        s.push_str("Shift+");
    }
    s.push_str(key);
    s
}

/// Find and run the command bound to this key. Returns true if handled.
fn dispatch(app: &mut WordApp, key: Key, m: Modifiers) -> bool {
    let Some(name) = key_name(key) else { return false };
    let reg = app.session.registry.clone();
    if let Some(spec) = reg.by_shortcut(&combo(m, name, true)) {
        // Replace's key opens its dialog; `edit.replace` itself replaces a match (and counts as an
        // edit: undo step, unsaved mark, F4's last command), so it isn't run from the key.
        if spec.id == "edit.replace" {
            let _ = app.run("ui.dialog", json!({"name": "replace"}));
            return true;
        }
        let _ = app.run(spec.id, json!({}));
        return true;
    }
    // Shift extends caret movement.
    if m.shift
        && let Some(spec) = reg.by_shortcut(&combo(m, name, false))
        && spec.id.starts_with("caret.")
    {
        let _ = app.run(spec.id, json!({"extend": true}));
        return true;
    }
    false
}

/// Events for the focused canvas: text, editing keys, clipboard, IME.
pub fn canvas_events(app: &mut WordApp, ctx: &egui::Context) {
    let events = ctx.input(|i| i.events.clone());
    for e in events {
        // While an input method is composing (Hangul syllable in progress), keys and clipboard
        // shortcuts belong to it: running a command would act on the text around an unfinished
        // syllable. Only IME events and text pass until the composition is committed or cleared.
        let composing = !app.canvas.ime_preedit.is_empty();
        if composing && matches!(e, egui::Event::Key { .. } | egui::Event::Paste(_) | egui::Event::Copy | egui::Event::Cut) {
            continue;
        }
        match e {
            egui::Event::Text(t) => {
                let m = ctx.input(|i| i.modifiers);
                if m.command || (m.ctrl && !cfg!(target_os = "macos")) {
                    continue;
                }
                if t.chars().all(|c| !c.is_control()) && !t.is_empty() {
                    let _ = app.run("text.insert", json!({"text": t}));
                }
            }
            egui::Event::Ime(egui::ImeEvent::Preedit { text, .. }) => app.canvas.ime_preedit = text,
            egui::Event::Ime(egui::ImeEvent::Commit(text)) => {
                app.canvas.ime_preedit.clear();
                commit(app, &text);
            }
            // egui-winit turns Ctrl+V / Ctrl+C / Ctrl+X with any extra Shift or Alt into these
            // events (no Key event reaches `dispatch`), so the modifiers choose the command here.
            egui::Event::Paste(ref t) => {
                let t = t.clone();
                if let Some(id) = take_menu_paste(app) {
                    let _ = app.run(id, json!({"text": t}));
                    continue;
                }
                let m = ctx.input(|i| i.modifiers);
                let _ = match clipboard_command(&e, m) {
                    Some("edit.pasteFormat") => app.run("edit.pasteFormat", json!({})),
                    Some(id) => app.run(id, json!({"text": t})),
                    None => continue,
                };
            }
            egui::Event::Copy | egui::Event::Cut => {
                let m = ctx.input(|i| i.modifiers);
                let Some(id) = clipboard_command(&e, m) else { continue };
                if id == "edit.copyFormat" {
                    let _ = app.run(id, json!({}));
                    continue;
                }
                if let Ok(r) = app.run(id, json!({}))
                    && let Some(t) = r.get("text").and_then(Value::as_str)
                    && !t.is_empty()
                {
                    ctx.copy_text(t.to_string());
                }
            }
            egui::Event::Key { key, pressed: true, modifiers, .. } => {
                if key == Key::Escape && app.session.painter.is_some() {
                    app.session.painter = None;
                    continue;
                }
                if key == Key::Escape && matches!(app.session.sel.focus.story, wordcraft_doc::StoryRef::Part(_)) && app.session.sel.is_collapsed() {
                    let _ = app.run("insert.closeHeader", json!({}));
                    continue;
                }
                dispatch(app, key, modifiers);
            }
            _ => {}
        }
    }
}

/// How long a paste asked for from the context menu waits for the system clipboard (ms).
const MENU_PASTE_MS: f64 = 1500.0;

/// The context menu's paste command (`edit.paste`, `edit.pasteMerge`, `edit.pasteText`), if one
/// was chosen recently: the menu asks the backend for the system clipboard
/// (`ViewportCommand::RequestPaste`), which arrives as an `Event::Paste` a frame later.
fn take_menu_paste(app: &mut WordApp) -> Option<&'static str> {
    let (id, at) = app.canvas.paste_as.take()?;
    (crate::now_ms() - at < MENU_PASTE_MS).then_some(id)
}

/// A context-menu paste whose clipboard text arrives while the canvas doesn't have the keyboard.
pub fn pending_menu_paste(app: &mut WordApp, ctx: &egui::Context) {
    if app.canvas.paste_as.is_none() {
        return;
    }
    let pasted = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Paste(t) = e { Some(t.clone()) } else { None }));
    if let Some(t) = pasted
        && let Some(id) = take_menu_paste(app)
    {
        let _ = app.run(id, json!({"text": t}));
    } else if app.canvas.paste_as.is_some_and(|(_, at)| crate::now_ms() - at >= MENU_PASTE_MS) {
        app.canvas.paste_as = None;
    }
}

/// The command for a clipboard event given the modifiers held with it:
/// Ctrl+V paste, Ctrl+Shift+V paste text only, Ctrl+Alt+V paste formatting,
/// Ctrl+C copy, Ctrl+Shift+C / Ctrl+Alt+C copy formatting, Ctrl+X cut.
pub fn clipboard_command(e: &egui::Event, m: Modifiers) -> Option<&'static str> {
    Some(match e {
        egui::Event::Paste(_) if m.alt && !m.shift => "edit.pasteFormat",
        egui::Event::Paste(_) if m.shift => "edit.pasteText",
        egui::Event::Paste(_) => "edit.paste",
        egui::Event::Copy if m.shift || m.alt => "edit.copyFormat",
        egui::Event::Copy => "edit.copy",
        egui::Event::Cut => "edit.cut",
        _ => return None,
    })
}

/// Insert an input method's committed text. On X11, winit reports a key that arrives while it
/// still thinks a composition is open as a `Commit` of the key's text (`event_processor.rs`,
/// `lookup_utf8` when `is_composing`), so a commit can carry a control character: a line break
/// runs Enter's command, other control characters are dropped (as `Event::Text` drops them).
pub fn commit(app: &mut WordApp, text: &str) {
    let mut run = String::new();
    for c in text.chars() {
        if c == '\r' || c == '\n' {
            if !run.is_empty() {
                let _ = app.run("text.insert", json!({"text": std::mem::take(&mut run)}));
            }
            dispatch(app, Key::Enter, Modifiers::NONE);
        } else if !c.is_control() {
            run.push(c);
        }
    }
    if !run.is_empty() {
        let _ = app.run("text.insert", json!({"text": run}));
    }
}

/// Command shortcuts when the canvas isn't focused but no text field is either.
pub fn global_shortcuts(app: &mut WordApp, ctx: &egui::Context) {
    if app.canvas.focused || ctx.egui_wants_keyboard_input() {
        return;
    }
    let events = ctx.input(|i| i.events.clone());
    for e in events {
        if let egui::Event::Key { key, pressed: true, modifiers, .. } = e
            && (modifiers.command || matches!(key, Key::F3 | Key::F4 | Key::F5 | Key::F7 | Key::F8 | Key::F9 | Key::F12))
        {
            dispatch(app, key, modifiers);
        }
    }
}
