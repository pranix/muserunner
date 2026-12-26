use android_activity::input::{InputEvent, MotionAction};
use android_activity::{AndroidApp, MainEvent, PollEvent};
use font8x8::UnicodeFonts;

fn glyph_for(c: char) -> [u8; 8] { font8x8::BASIC_FONTS.get(c).unwrap_or([0; 8]) }
fn rand(state: &mut u64) -> f32 {
    *state ^= *state << 13; *state ^= *state >> 7; *state ^= *state << 17;
    ((*state >> 32) as u32 % 10000) as f32 / 10000.0
}

// Crush decides the spawn pattern: a tiny program emits obstacle kinds.
fn spawn_pattern(seed: u64) -> Vec<i64> {
    let src = format!(
        "fn main() {{ let s = {seed} let out = [] let i = 0 while i < 64 {{ s = (s * 1103515245 + 12345) % 2147483648 out = out + [s % 3] i = i + 1 }} print(out) }}"
    );
    let Ok(program) = crush_lang_sdk::compile::compile_crush_source(&src) else { return vec![0; 64] };
    let mut vm = crush_vm::PortableVm::new(program);
    vm.set_quotas(crush_vm::Quotas { max_steps: 10_000_000, ..Default::default() });
    vm.set_host_caps(crush_lang_sdk::HostCapsBuilder::new().args(vec![]).stdlib(true).build());
    let _ = vm.run();
    vm.take_output().chars().filter(|c| c.is_ascii_digit())
        .map(|c| c as i64 - '0' as i64).collect()
}

struct Obstacle { x: f32, kind: i64, phase: f32 } // 0 spike 1 block 2 bird 3 walker 4 bat
struct Coin { x: f32, y: f32, taken: bool }
struct Power { x: f32, y: f32, kind: u32, taken: bool } // 0 shield 1 magnet 2 slow
struct Particle { x: f32, y: f32, vx: f32, vy: f32, life: f32, color: &'static str }

fn scene_html(w: usize, h: usize, runner_y: f32, duck: bool, obs: &[Obstacle],
              score: u64, dead: bool, scroll: f32, coins: &[Coin], parts: &[Particle], best: u64, coin_count: u64, powers: &[Power], shield: bool, level: u64, combo: u64, paused: bool, countdown: u64, new_best: bool) -> String {
    let ground = h as f32 * 0.78;
    let rx = w as f32 * 0.18;
    let (rw, rh) = if duck { (90.0, 44.0) } else { (56.0, 84.0) };
    let ry = ground - rh - runner_y;
    let mut items = String::new();
    // parallax stars/hills via absolutely positioned divs
    for i in 0..14 {
        let sx = ((i as f32 * 173.0 - scroll * 0.3) % (w as f32 + 40.0) + w as f32 + 40.0) % (w as f32 + 40.0);
        let sy = 60.0 + (i as f32 * 67.0) % (h as f32 * 0.35);
        items += &format!("<div style='position:absolute;left:{sx}px;top:{sy}px;width:5px;height:5px;background:#ffe9a8;border-radius:3px'></div>");
    }
    // moon + hills (parallax)
    items += &format!("<div style='position:absolute;right:70px;top:90px;width:74px;height:74px;background:#f5eeda;border-radius:37px'></div>");
    for i in 0..5 {
        let hx = ((i as f32 * 340.0 - scroll * 0.5) % (w as f32 + 340.0) + w as f32 + 340.0) % (w as f32 + 340.0) - 170.0;
        items += &format!("<div style='position:absolute;left:{hx}px;top:{}px;width:340px;height:340px;background:#241a45;border-radius:170px'></div>", ground - 150.0);
    }
    for o in obs {
        match o.kind {
            0 => items += &format!("<div style='position:absolute;left:{}px;top:{}px;width:0;height:0;border-left:26px solid transparent;border-right:26px solid transparent;border-bottom:64px solid #e74c3c'></div>", o.x, ground - 64.0),
            1 => items += &format!("<div style='position:absolute;left:{}px;top:{}px;width:58px;height:58px;background:linear-gradient(#f39c12,#d35400);border-radius:8px'></div>", o.x, ground - 58.0),
            2 => items += &format!("<div style='position:absolute;left:{}px;top:{}px;width:64px;height:30px;background:#9b59b6;border-radius:15px'></div>", o.x, ground - 130.0),
            3 => items += &format!("<div style='position:absolute;left:{}px;top:{}px;width:52px;height:72px;background:linear-gradient(#e67e22,#a04000);border-radius:10px'></div><div style='position:absolute;left:{}px;top:{}px;width:10px;height:10px;background:#fff;border-radius:5px'></div>", o.x, ground - 72.0, o.x + 12.0, ground - 58.0),
            _ => { let by = ground - 170.0 + (o.phase * 0.09).sin() * 42.0;
                   items += &format!("<div style='position:absolute;left:{}px;top:{by}px;width:56px;height:28px;background:#5d3a8a;border-radius:14px'></div>", o.x); }
        }
    }
    for p in powers.iter().filter(|p| !p.taken) {
        let (bg, label) = match p.kind { 0 => ("#3498db", "S"), 1 => ("#e91e63", "M"), _ => ("#00bcd4", "T") };
        items += &format!("<div style='position:absolute;left:{}px;top:{}px;width:44px;height:44px;background:{bg};border-radius:22px;color:#fff;font-size:28px;text-align:center'>{label}</div>", p.x, p.y);
    }
    if shield {
        items += &format!("<div style='position:absolute;left:{}px;top:{}px;width:{}px;height:{}px;border:4px solid #5dade2;border-radius:24px'></div>", rx - 14.0, ry - 14.0, rw + 28.0, rh + 28.0);
    }
    for c in coins.iter().filter(|c| !c.taken) {
        items += &format!("<div style='position:absolute;left:{}px;top:{}px;width:34px;height:34px;background:linear-gradient(#ffe066,#f39c12);border-radius:17px'></div>", c.x, c.y);
    }
    for p in parts {
        items += &format!("<div style='position:absolute;left:{}px;top:{}px;width:8px;height:8px;background:{};border-radius:4px'></div>", p.x, p.y, p.color);
    }
    let banner = if dead {
        let nb = if new_best { "<div style='color:#ffe066;font-size:30px'>NEW&nbsp;BEST!</div>" } else { "" };
        format!("<div style='position:absolute;left:{}px;top:{}px;width:{}px;background:#141428;border-radius:18px;text-align:center;color:#ffffff;padding:28px'><div style='font-size:48px'>GAME&nbsp;OVER</div>{nb}<div style='font-size:30px'>score&nbsp;{score}&nbsp;&nbsp;best&nbsp;{best}</div><div style='font-size:26px;color:#b8e6c8'>coins&nbsp;{coin_count}&nbsp;&nbsp;level&nbsp;{level}&nbsp;&nbsp;combo&nbsp;x{combo}</div><div style='font-size:24px;color:#8fa3bf'>tap&nbsp;to&nbsp;retry</div></div>",
            w as f32 * 0.14, h as f32 * 0.30, w as f32 * 0.72)
    } else if paused {
        format!("<div style='position:absolute;left:0;top:{}px;width:{w}px;text-align:center;color:#ffffff;font-size:52px'>PAUSED</div><div style='position:absolute;left:0;top:{}px;width:{w}px;text-align:center;color:#b8e6c8;font-size:26px'>tap&nbsp;top-right&nbsp;to&nbsp;resume</div>", h as f32 * 0.38, h as f32 * 0.46)
    } else if countdown > 0 {
        format!("<div style='position:absolute;left:0;top:{}px;width:{w}px;text-align:center;color:#ffe066;font-size:96px'>{}</div><div style='position:absolute;left:{}px;top:{}px;width:{}px;background:#141428;border-radius:18px;text-align:center;color:#ffffff;padding:24px'><div style='font-size:34px'>HOW&nbsp;TO&nbsp;PLAY</div><div style='font-size:26px;color:#b8e6c8'>JUMP button - jump, tap again in air for double jump</div><div style='font-size:26px;color:#b8e6c8'>DUCK button - duck under birds and bats</div><div style='font-size:26px;color:#ffe066'>grab coins for combo - S shield, M magnet, T slow</div><div style='font-size:24px;color:#8fa3bf'>|| top-right pauses</div></div>", h as f32 * 0.20, (countdown + 29) / 30, w as f32 * 0.08, h as f32 * 0.36, w as f32 * 0.84)
    } else { String::new() };
    let (sky1, sky2) = match level % 4 {
        0 => ("#1a1a3e", "#3b2a5e"), 1 => ("#0d2b45", "#145374"),
        2 => ("#3e1a2e", "#7a2a4a"), _ => ("#12351f", "#1f5c3a"),
    };
    format!(
"<html><head><style>body{{margin:0;background:#141428}}div{{box-sizing:border-box}}</style></head><body>
<div style='position:relative;width:{w}px;height:{h}px;background:linear-gradient({sky1},{sky2})'>
{items}
<div style='position:absolute;left:0;top:{ground}px;width:{w}px;height:{}px;background:linear-gradient(#2ecc71,#1e8449)'></div>
<div style='position:absolute;left:{rx}px;top:{ry}px;width:{rw}px;height:{rh}px;background:linear-gradient(#7cfc90,#27ae60);border-radius:14px'></div>
<div style='position:absolute;left:{}px;top:{}px;width:12px;height:12px;background:#141428;border-radius:6px'></div>
<div style='position:absolute;left:{}px;top:{}px;width:16px;height:26px;background:#1e8449;border-radius:6px'></div>
<div style='position:absolute;left:{}px;top:{}px;width:16px;height:26px;background:#145a32;border-radius:6px'></div>
<div style='position:absolute;left:16px;top:104px;width:560px;height:150px;background:#141428;border-radius:16px'></div>
<div style='position:absolute;left:36px;top:122px;color:#ffffff;font-size:36px'>SCORE&nbsp;&nbsp;{score}</div>
<div style='position:absolute;left:36px;top:168px;color:#ffe066;font-size:24px'>best&nbsp;{best}&nbsp;&nbsp;coins&nbsp;{coin_count}</div>
<div style='position:absolute;left:36px;top:206px;color:#b8e6c8;font-size:24px'>LV&nbsp;{level}&nbsp;&nbsp;combo&nbsp;x{combo}</div>
<div style='position:absolute;right:24px;top:104px;width:64px;height:64px;background:#141428;border-radius:14px;color:#ffffff;font-size:34px;text-align:center'>||</div>
<div style='position:absolute;left:36px;bottom:120px;width:170px;height:170px;background:#141428;border-radius:85px;color:#b8e6c8;font-size:30px;text-align:center;padding-top:62px'>v DUCK</div>
<div style='position:absolute;right:36px;bottom:120px;width:170px;height:170px;background:#1e8449;border-radius:85px;color:#ffffff;font-size:30px;text-align:center;padding-top:62px'>^ JUMP</div>
{banner}
</div></body></html>",
        h as f32 - ground, rx + rw - 24.0, ry + 16.0,
        rx + 8.0 + ((scroll * 0.06).sin() * 10.0), ry + rh - 4.0,
        rx + rw - 24.0 - ((scroll * 0.06).sin() * 10.0), ry + rh - 4.0)
}

fn raster(cmds: &noonoo_paint::CommandList, buf: &mut [u32], stride: usize, w: usize, h: usize) {
    let px = |c: &noonoo_paint::Color| 0xFF000000 | ((c.b as u32) << 16) | ((c.g as u32) << 8) | c.r as u32;
    for cmd in cmds.commands() {
        match cmd {
            noonoo_paint::Command::FillRect { rect, color, .. } => {
                let (x0, y0) = (rect.x.max(0.0) as usize, rect.y.max(0.0) as usize);
                let (x1, y1) = (((rect.x + rect.width) as usize).min(w), ((rect.y + rect.height) as usize).min(h));
                for y in y0..y1 { for x in x0..x1 { buf[y * stride + x] = px(color); } }
            }
            noonoo_paint::Command::FillGradient { rect, stops, .. } => {
                if stops.is_empty() { continue; }
                let (x0, y0) = (rect.x.max(0.0) as usize, rect.y.max(0.0) as usize);
                let (x1, y1) = (((rect.x + rect.width) as usize).min(w), ((rect.y + rect.height) as usize).min(h));
                let (a, b) = (&stops.first().unwrap().color, &stops.last().unwrap().color);
                for y in y0..y1 {
                    let t = if y1 > y0 { (y - y0) as f32 / (y1 - y0) as f32 } else { 0.0 };
                    let mix = |u: u8, v: u8| (u as f32 + (v as f32 - u as f32) * t) as u32;
                    let c = 0xFF000000 | (mix(a.b, b.b) << 16) | (mix(a.g, b.g) << 8) | mix(a.r, b.r);
                    for x in x0..x1 { buf[y * stride + x] = c; }
                }
            }
            noonoo_paint::Command::FillPolygon { points, color } => {
                if points.len() < 3 { continue; }
                let min_y = points.iter().map(|p| p.y).fold(f32::MAX, f32::min).max(0.0) as usize;
                let max_y = (points.iter().map(|p| p.y).fold(f32::MIN, f32::max) as usize).min(h);
                for y in min_y..max_y {
                    let fy = y as f32 + 0.5;
                    let mut xs: Vec<f32> = Vec::new();
                    for i in 0..points.len() {
                        let (p, q) = (&points[i], &points[(i + 1) % points.len()]);
                        if (p.y <= fy && q.y > fy) || (q.y <= fy && p.y > fy) {
                            xs.push(p.x + (fy - p.y) / (q.y - p.y) * (q.x - p.x));
                        }
                    }
                    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    for pair in xs.chunks(2) {
                        if pair.len() == 2 {
                            let (x0, x1) = ((pair[0].max(0.0) as usize), ((pair[1] as usize).min(w)));
                            for x in x0..x1 { buf[y * stride + x] = px(color); }
                        }
                    }
                }
            }
            noonoo_paint::Command::DrawText { text, x, y, font_size, color } => {
                let scale = ((*font_size / 13.0).round() as usize).max(1); // match noonoo MetricShaper advance, else words overlap
                for (col, c) in text.chars().enumerate() {
                    let glyph = glyph_for(c);
                    for gy in 0..8 { for gx in 0..8 {
                        if glyph[gy] & (1 << gx) != 0 {
                            for dy in 0..scale { for dx in 0..scale {
                                let xx = *x as usize + col * (8 * scale) + gx * scale + dx;
                                let yy = (*y as usize).saturating_sub(8 * scale) + gy * scale + dy;
                                if xx < w && yy < h { buf[yy * stride + xx] = px(color); }
                            } }
                        }
                    } }
                }
            }
            _ => {}
        }
    }
}

#[no_mangle]
fn android_main(app: AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info));
    std::panic::set_hook(Box::new(|info| {
        log::error!("muserunner panic: {info}");
    }));
    let pattern = spawn_pattern(20261224);
    let audio: Option<std::sync::mpsc::Sender<(f32, f32, f32)>> = None; // audio skipped 2026-12-25: cpal/AAudio init kills app on Android 17/One UI 9 even on a thread
    if let Some(a) = &audio { let _ = a.send((880.0, 0.12, 0.25)); }
    log::info!("muserunner: crush spawn pattern {pattern:?}");
    let mut rng: u64 = 0x12345678;
    let mut obs: Vec<Obstacle> = Vec::new();
    let mut runner_y = 0.0f32;
    let mut vy = 0.0f32;
    let mut duck_until = 0u64;
    let mut score = 0u64;
    let mut frame = 0u64;
    let mut dead = false;
    let mut spawn_idx = 0usize;
    let mut coins: Vec<Coin> = Vec::new();
    let mut parts: Vec<Particle> = Vec::new();
    let mut coin_count = 0u64;
    let mut jumps = 0u32;
    let mut powers: Vec<Power> = Vec::new();
    let mut shield = false;
    let mut magnet_until = 0u64;
    let mut slow_until = 0u64;
    let mut combo = 1u64;
    let mut last_level = 1u64;
    let mut invuln_until = 0u64;
    let mut paused = false;
    let mut countdown = 90u64;
    let mut new_best = false;
    let best_path = app.internal_data_path().map(|p| p.join("best.txt"));
    let mut best: u64 = best_path.as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    loop {
        let mut tapped: Option<(f32, f32)> = None;
        app.poll_events(Some(std::time::Duration::from_millis(16)), |event| {
            if let PollEvent::Main(MainEvent::Destroy) = event { std::process::exit(0); }
        });
        if let Ok(mut iter) = app.input_events_iter() {
            loop {
                let mut read = false;
                if !iter.next(|event| {
                    read = true;
                    if let InputEvent::MotionEvent(m) = event {
                        if m.action() == MotionAction::Down {
                            if let Some(p) = m.pointers().next() { tapped = Some((p.x(), p.y())); }
                        }
                    }
                    android_activity::InputStatus::Handled
                }) { break; }
                if !read { break; }
            }
        }
        let Some(window) = app.native_window() else { continue };
        let (w, h) = (window.width() as usize, window.height() as usize);
        if w == 0 || h == 0 { continue; }
        if let Some((tx, ty)) = tapped {
            if tx > w as f32 - 110.0 && ty < 190.0 && !dead {
                paused = !paused;
            } else if paused {
                // taps elsewhere do nothing while paused
            } else if dead {
                obs.clear(); coins.clear(); powers.clear(); shield = false; combo = 1; score = 0; coin_count = 0; dead = false; runner_y = 0.0; vy = 0.0; jumps = 0; countdown = 60; new_best = false; last_level = 1;
            } else if tx > w as f32 / 2.0 {
                if jumps < 2 { vy = h as f32 * 0.0165; jumps += 1; if let Some(a) = &audio { let _ = a.send((if jumps == 1 { 520.0 } else { 780.0 }, 0.1, 0.22)); }
                    for _ in 0..10 { parts.push(Particle { x: w as f32 * 0.18 + 28.0, y: h as f32 * 0.78 - runner_y,
                        vx: (rand(&mut rng) - 0.5) * 6.0, vy: rand(&mut rng) * 3.0, life: 1.0, color: "#7cfc90" }); }
                }
            } else {
                duck_until = frame + 28;
            }
        }
        let duck = frame < duck_until && runner_y == 0.0;
        if !dead && !paused && countdown == 0 {
            // physics
            if vy != 0.0 || runner_y > 0.0 {
                runner_y += vy;
                vy -= h as f32 * 0.00085;
                if runner_y <= 0.0 { runner_y = 0.0; vy = 0.0; jumps = 0; }
            }
            let level = 1 + score / 1800;
            if level > last_level { last_level = level;
                if let Some(a) = &audio { let _ = a.send((660.0, 0.12, 0.22)); let _ = a.send((880.0, 0.12, 0.22)); let _ = a.send((1100.0, 0.2, 0.22)); } }
            let mut speed = (w as f32 * 0.008 + score as f32 * 0.0022).min(w as f32 * 0.02);
            if frame < slow_until { speed *= 0.55; }
            for o in obs.iter_mut() {
                o.x -= speed + if o.kind == 3 { 2.2 } else { 0.0 };
                o.phase += 1.0;
            }
            // chiptune loop
            if frame % 22 == 0 {
                let notes = [262.0, 330.0, 392.0, 523.0, 392.0, 330.0, 440.0, 349.0];
                if let Some(a) = &audio { let _ = a.send((notes[(frame / 22 % 8) as usize], 0.16, 0.05)); }
            }
            obs.retain(|o| o.x > -90.0);
            if frame % 85 == 0 && obs.iter().all(|o| o.x < w as f32 - 420.0) {
                let mut kind = pattern.get(spawn_idx % pattern.len().max(1)).copied().unwrap_or(0);
                spawn_idx += 1;
                if level >= 2 && rand(&mut rng) < 0.3 { kind = 3; }
                if level >= 3 && rand(&mut rng) < 0.25 { kind = 4; }
                obs.push(Obstacle { x: w as f32 + 40.0 + rand(&mut rng) * 120.0, kind, phase: rand(&mut rng) * 10.0 });
            }
            if frame % 700 == 350 {
                powers.push(Power { x: w as f32 + 60.0, y: h as f32 * 0.78 - 150.0,
                    kind: (rand(&mut rng) * 3.0) as u32 % 3, taken: false });
            }
            for p in powers.iter_mut() { p.x -= speed; }
            powers.retain(|p| p.x > -70.0 && !p.taken);
            if frame % 140 == 70 {
                let cy = h as f32 * 0.78 - 70.0 - rand(&mut rng) * 90.0;
                for k in 0..4 { coins.push(Coin { x: w as f32 + 60.0 + k as f32 * 56.0, y: cy, taken: false }); }
            }
            for c in coins.iter_mut() { c.x -= speed; }
            coins.retain(|c| c.x > -60.0 && !c.taken);
            for p in parts.iter_mut() { p.x += p.vx; p.y += p.vy; p.vy += 0.25; p.life -= 0.03; }
            parts.retain(|p| p.life > 0.0);
            score += 1;
            // collision
            let ground = h as f32 * 0.78;
            let rx = w as f32 * 0.18;
            let (rw, rh) = if duck { (90.0, 44.0) } else { (56.0, 84.0) };
            let ry = ground - rh - runner_y;
            for o in &obs {
                let (ow, oy, oh) = match o.kind {
                    0 => (52.0, ground - 64.0, 64.0),
                    1 => (58.0, ground - 58.0, 58.0),
                    2 => (64.0, ground - 130.0, 30.0),
                    3 => (52.0, ground - 72.0, 72.0),
                    _ => (56.0, ground - 170.0 + (o.phase * 0.09).sin() * 42.0, 28.0),
                };
                if rx + rw - 16.0 > o.x + 14.0 && rx + 16.0 < o.x + ow - 14.0
                    && ry + rh - 10.0 > oy + 10.0 && ry + 10.0 < oy + oh - 10.0 {
                    if shield && frame >= invuln_until {
                        shield = false; combo = 1; invuln_until = frame + 90;
                        if let Some(a) = &audio { let _ = a.send((990.0, 0.2, 0.25)); }
                        // knock the obstacle away
                        // (mark by moving it offscreen via phase hack below)
                    } else if frame >= invuln_until {
                    dead = true; if let Some(a) = &audio { let _ = a.send((160.0, 0.45, 0.3)); let _ = a.send((110.0, 0.6, 0.3)); }
                    if score / 6 > best { best = score / 6; new_best = true;
                        if let Some(p) = &best_path { let _ = std::fs::write(p, best.to_string()); } }
                    for _ in 0..36 { parts.push(Particle { x: rx + 28.0, y: ry + 40.0,
                        vx: (rand(&mut rng) - 0.5) * 14.0, vy: -rand(&mut rng) * 10.0, life: 1.0, color: "#ff6b6b" }); }
                    }
                }
            }
        }
        // coin pickup (needs runner box; recompute cheaply)
        if !dead && !paused && countdown == 0 {
            let ground = h as f32 * 0.78;
            let rx = w as f32 * 0.18;
            let (rw, rh) = if duck { (90.0, 44.0) } else { (56.0, 84.0) };
            let ry = ground - rh - runner_y;
            for c in coins.iter_mut() {
                if !c.taken && c.x + 52.0 > rx - 18.0 && c.x < rx + rw + 18.0 && c.y + 52.0 > ry - 18.0 && c.y < ry + rh + 18.0 {
                    c.taken = true; coin_count += 1; combo = (combo + 1).min(8); score += 30 * combo; if let Some(a) = &audio { let _ = a.send((1320.0, 0.09, 0.2)); let _ = a.send((1760.0, 0.14, 0.15)); }
                    for _ in 0..8 { parts.push(Particle { x: c.x + 17.0, y: c.y + 17.0,
                        vx: (rand(&mut rng) - 0.5) * 8.0, vy: -rand(&mut rng) * 6.0, life: 1.0, color: "#ffe066" }); }
                }
            }
        }
        if !dead && !paused && countdown == 0 {
            let ground = h as f32 * 0.78;
            let rx = w as f32 * 0.18;
            let (rw, rh) = if duck { (90.0, 44.0) } else { (56.0, 84.0) };
            let ry = ground - rh - runner_y;
            if frame < magnet_until {
                for c in coins.iter_mut() {
                    let dx = (rx + rw / 2.0) - c.x;
                    let dy = (ry + rh / 2.0) - c.y;
                    if dx.abs() < 340.0 && dy.abs() < 340.0 {
                        c.x += dx * 0.08; c.y += dy * 0.08;
                    }
                }
            }
            for p in powers.iter_mut() {
                if !p.taken && p.x + 44.0 > rx && p.x < rx + rw && p.y + 44.0 > ry && p.y < ry + rh {
                    p.taken = true;
                    match p.kind {
                        0 => shield = true,
                        1 => magnet_until = frame + 600,
                        _ => slow_until = frame + 480,
                    }
                    if let Some(a) = &audio { let _ = a.send((1046.0, 0.12, 0.22)); let _ = a.send((1568.0, 0.18, 0.22)); }
                }
            }
        }
        let level = 1 + score / 1800;
        let html = scene_html(w, h, runner_y, duck, &obs, score / 6, dead, frame as f32 * 6.0, &coins, &parts, best, coin_count, &powers, shield, level, combo, paused, countdown, new_best);
        let engine = noonoo_engine::Engine::from_html(&html);
        let cmds = engine.paint(
            noonoo_geometry::Size { width: w as f32, height: h as f32 },
            &noonoo_text::MetricShaper,
        );
        let _ = window.set_buffers_geometry(w as i32, h as i32,
            Some(ndk::hardware_buffer_format::HardwareBufferFormat::R8G8B8A8_UNORM));
        let Ok(mut guard) = window.lock(None) else { continue };
        let stride = guard.stride() as usize;
        let buf: &mut [u32] = unsafe { std::slice::from_raw_parts_mut(guard.bits().cast::<u32>(), stride * h) };
        for p in buf.iter_mut() { *p = 0xFF281414; }
        raster(&cmds, buf, stride, w, h);
        if !paused && countdown > 0 { countdown -= 1; }
        frame += 1;
    }
}

// --- host-side audio: synthesized tones via cpal (AAudio on Android) ---
pub struct Audio {
    tx: std::sync::mpsc::Sender<(f32, f32, f32)>, // freq hz, seconds, volume
    _stream: cpal::Stream,
}
impl Audio {
    pub fn new() -> Option<Self> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        let config = device.default_output_config().ok()?;
        let sample_rate = config.sample_rate().0 as f32;
        let channels = config.channels() as usize;
        let (tx, rx) = std::sync::mpsc::channel::<(f32, f32, f32)>();
        let mut voices: Vec<(f32, f32, f32, f32)> = Vec::new(); // freq, remaining, total, vol
        let mut phase = 0.0f32;
        let stream = device.build_output_stream(
            &config.into(),
            move |data: &mut [f32], _| {
                while let Ok((f, secs, vol)) = rx.try_recv() {
                    voices.push((f, secs, secs, vol));
                }
                for frame in data.chunks_mut(channels) {
                    let mut sample = 0.0f32;
                    for v in voices.iter_mut() {
                        if v.1 > 0.0 {
                            let env = (v.1 / v.2).min(1.0);
                            sample += (phase * v.0 * std::f32::consts::TAU).sin() * v.3 * env;
                            v.1 -= 1.0 / sample_rate;
                        }
                    }
                    phase += 1.0 / sample_rate;
                    if phase > 1.0 { phase -= 1.0; }
                    for s in frame.iter_mut() { *s = sample.clamp(-0.9, 0.9); }
                }
                voices.retain(|v| v.1 > 0.0);
            },
            |e| log::error!("audio error: {e}"),
            None,
        ).ok()?;
        stream.play().ok()?;
        Some(Self { tx, _stream: stream })
    }
    pub fn tone(&self, freq: f32, secs: f32, vol: f32) {
        let _ = self.tx.send((freq, secs, vol));
    }
}
