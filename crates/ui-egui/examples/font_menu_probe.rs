//! Local probe: opens the Home ribbon font dropdown headlessly and times each frame.
//! `cargo run --release -p wordcraft-ui-egui --example font_menu_probe -- <x> <y> <frames> [shot.png]`

use wordcraft_engine::Session;
use wordcraft_ui_egui::{Services, WordApp};

static READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (x, y): (f32, f32) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let frames: usize = a[3].parse().unwrap();
    let mut app = WordApp::new(Session::new(wordcraft_doc::Document::new()), Services::default());
    app.integrated_titlebar = true;
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_pixels_per_point(1.0)
        .with_max_steps(1_000_000)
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
    for _ in 0..8 {
        step(&mut h);
    }
    if let Some(p) = a.get(4) {
        h.render().unwrap().save(format!("{p}.before.png")).unwrap();
    }
    let pos = egui::pos2(x, y);
    h.input_mut().events.push(egui::Event::PointerMoved(pos));
    step(&mut h);
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        step(&mut h);
    }
    let t0 = std::time::Instant::now();
    for i in 0..frames {
        let t = std::time::Instant::now();
        step(&mut h);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        if i < 5 || ms > 100.0 || i % 50 == 0 {
            println!("frame {i}: {ms:.1} ms (total {:.1} s)", t0.elapsed().as_secs_f64());
        }
    }
    println!("TOTAL {frames} frames after click: {:.2} s", t0.elapsed().as_secs_f64());
    if let Some(p) = a.get(4) {
        h.render().unwrap().save(format!("{p}.after.png")).unwrap();
    }
    // Optional: click a menu entry at (x2, y2), then type text into the document.
    if let (Some(x2), Some(y2), Some(text)) = (a.get(5), a.get(6), a.get(7)) {
        let pos = egui::pos2(x2.parse().unwrap(), y2.parse().unwrap());
        h.input_mut().events.push(egui::Event::PointerMoved(pos));
        step(&mut h);
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
            step(&mut h);
        }
        for _ in 0..20 {
            step(&mut h);
        }
        h.input_mut().events.push(egui::Event::Text(text.clone()));
        for _ in 0..30 {
            step(&mut h);
        }
        if let Some(p) = a.get(4) {
            h.render().unwrap().save(format!("{p}.typed.png")).unwrap();
        }
    }
}

fn step(h: &mut egui_kittest::Harness<'_, WordApp>) {
    let mut raw = std::mem::take(h.input_mut());
    h.state_mut().raw_input_hook(&mut raw);
    *h.input_mut() = raw;
    h.step();
}
