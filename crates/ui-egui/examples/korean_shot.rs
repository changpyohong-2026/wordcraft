//! Local: headless screenshots of the Korean interface, and a report of the interface strings it
//! looked up without a Korean translation.
//!
//! `cargo run --release -p wordcraft-ui-egui --example korean_shot -- <out_dir>`
//!
//! Walks every ribbon tab, every Backstage page and every dialog in Korean (lookups recorded,
//! `i18n::start_recording`), saves PNGs of a few of them, and writes `i18n_walk_report.txt`
//! (distinct keys looked up, and the ones without a translation).

use egui::{Event, ImeEvent};
use wordcraft_engine::Session;
use wordcraft_ui_egui::{Services, WordApp, dialogs::Dialog, i18n};

static READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("usage: korean_shot <out_dir>"));
    std::fs::create_dir_all(&out).expect("out dir");
    let mut app = WordApp::new(Session::new(wordcraft_engine::sample::sample_document()), Services::default());
    app.integrated_titlebar = true;
    app.ui.language = "ko".into();
    i18n::start_recording();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_pixels_per_point(1.0)
        .with_max_steps(100_000)
        .wgpu()
        .build_ui_state(
            |ui, app: &mut WordApp| {
                if !READY.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
    READY.store(true, std::sync::atomic::Ordering::Relaxed);
    let steps = |h: &mut egui_kittest::Harness<'_, WordApp>, n: usize| {
        for _ in 0..n {
            h.step();
        }
    };
    let shot = |h: &mut egui_kittest::Harness<'_, WordApp>, name: &str| {
        let p = out.join(name);
        h.render().expect("render").save(&p).expect("save png");
        println!("wrote {}", p.display());
    };
    steps(&mut h, 8);
    shot(&mut h, "ko_home.png");

    // Every ribbon tab (the table tabs show with the caret in a table: the sample has one).
    for tab in ["Insert", "Draw", "Design", "Layout", "References", "Mailings", "Review", "View", "Help"] {
        h.state_mut().ui.tab = tab.into();
        steps(&mut h, 3);
        if tab == "Insert" || tab == "Review" {
            shot(&mut h, &format!("ko_tab_{}.png", tab.to_lowercase()));
        }
    }
    let _ = h.state_mut().run("select.text", serde_json::json!({"text": "Light table"}));
    for tab in ["Table Design", "Table Layout"] {
        h.state_mut().ui.tab = tab.into();
        steps(&mut h, 3);
    }
    h.state_mut().ui.tab = "Home".into();

    // Panes.
    for id in ["view.navigationPane", "view.stylesPane", "view.commentsPane"] {
        let _ = h.state_mut().run(id, serde_json::json!({"value": true}));
        steps(&mut h, 3);
    }
    shot(&mut h, "ko_panes.png");
    for id in ["view.navigationPane", "view.stylesPane", "view.commentsPane"] {
        let _ = h.state_mut().run(id, serde_json::json!({"value": false}));
    }

    // Backstage pages.
    h.state_mut().ui.backstage = true;
    for page in ["home", "open", "info", "export", "options"] {
        h.state_mut().ui.backstage_page = page.into();
        steps(&mut h, 3);
        if page == "options" || page == "home" {
            shot(&mut h, &format!("ko_backstage_{page}.png"));
        }
    }
    h.state_mut().ui.backstage = false;
    steps(&mut h, 3);

    // Every dialog.
    for name in [
        "font",
        "paragraph",
        "find",
        "replace",
        "goto",
        "insertTable",
        "pageSetup",
        "link",
        "bookmark",
        "wordCount",
        "zoom",
        "watermark",
        "newStyle",
        "about",
        "contributors",
        "models",
    ] {
        let d = Dialog::open(name, h.state_mut());
        h.state_mut().dialog = d;
        steps(&mut h, 3);
        if name == "font" || name == "paragraph" {
            shot(&mut h, &format!("ko_dialog_{name}.png"));
        }
        h.state_mut().dialog = None;
        steps(&mut h, 2);
    }
    h.state_mut().dialog = Some(Dialog::SaveChanges);
    steps(&mut h, 3);
    h.state_mut().dialog = None;
    // Command search in Korean.
    h.state_mut().dialog = Some(Dialog::Commands { query: "표".into() });
    steps(&mut h, 4);
    shot(&mut h, "ko_dialog_commands.png");
    h.state_mut().dialog = None;
    steps(&mut h, 3);

    // A Hangul composition at the caret (as fcitx5-hangul sends it), drawn before commit.
    let _ = h.state_mut().run("caret.docEnd", serde_json::json!({}));
    h.state_mut().canvas.want_focus = true;
    steps(&mut h, 3);
    h.event(Event::Ime(ImeEvent::Preedit { text: String::new(), active_range_chars: None }));
    h.event(Event::Ime(ImeEvent::Commit("한국어 입력 ".into())));
    h.event(Event::Ime(ImeEvent::Preedit { text: "확".into(), active_range_chars: None }));
    steps(&mut h, 3);
    shot(&mut h, "ko_ime_preedit.png");

    let (seen, missed) = i18n::report();
    let mut rep = format!("distinct keys looked up in Korean: {}\nwithout a Korean translation: {}\n\n", seen.len(), missed.len());
    for m in &missed {
        rep.push_str(&format!("MISS\t{}\n", m.replace('\n', "\\n")));
    }
    let p = out.join("i18n_walk_report.txt");
    std::fs::write(&p, rep).expect("write report");
    println!("seen {} missed {} -> {}", seen.len(), missed.len(), p.display());
}
