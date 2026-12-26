use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, CenterBox, ContentFit,
    CssProvider, Entry, FlowBox, Image, Label, Orientation, Picture, Scale, ScrolledWindow,
    SelectionMode, Stack, StackTransitionType,
};
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;

const LOGO_PNG: &[u8] = include_bytes!("../../slick-shell/assets/logo.png");
const ICON_SEARCH: &[u8] = include_bytes!("../../slick-shell/assets/search.png");
const ICON_MENU: &[u8] = include_bytes!("../../slick-shell/assets/menu.png");
const ICON_BACK: &[u8] = include_bytes!("../../slick-shell/assets/back.png");
const CSS_LIGHT: &str = include_str!("style_light.css");
const CSS_DARK: &str = include_str!("style_dark.css");

const FOOT_LIGHT_INI: &str = "[main]\ninitial-color-theme=light\n";
const FOOT_DARK_INI: &str = "[main]\ninitial-color-theme=dark\n";

fn config_home() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/slick".into());
    PathBuf::from(home).join(".config")
}

fn current_theme() -> String {
    slick_theme::read_theme_name()
}

fn apply_theme(theme: &str, provider: &CssProvider) {
    let cfg = config_home();
    let slick_dir = cfg.join("slickos");
    let _ = fs::create_dir_all(&slick_dir);
    let _ = fs::write(slick_dir.join("theme"), format!("{theme}\n"));

    let is_light = slick_theme::is_light(theme);
    let foot_dir = cfg.join("foot");
    let _ = fs::create_dir_all(&foot_dir);
    let foot_cfg = if is_light { FOOT_LIGHT_INI } else { FOOT_DARK_INI };
    let _ = fs::write(foot_dir.join("theme.ini"), foot_cfg);
    let sig = if is_light { "-USR2" } else { "-USR1" };
    let _ = Command::new("pkill").args([sig, "-x", "foot"]).spawn();

    slick_theme::apply_css_variants(provider, CSS_DARK, CSS_LIGHT);
}

fn read_wallpaper() -> String {
    fs::read_to_string(config_home().join("slickos/wallpaper"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && std::path::Path::new(s).exists())
        .unwrap_or_else(|| "/usr/share/slickos/wallpaper.png".to_string())
}

fn apply_wallpaper(path: &str) {
    let slick_dir = config_home().join("slickos");
    let _ = fs::create_dir_all(&slick_dir);
    let _ = fs::write(slick_dir.join("wallpaper"), format!("{path}\n"));
    let escaped = path.replace('\'', "'\\''");
    let cmd = format!(
        "pkill -x swaybg 2>/dev/null || true; nohup swaybg -i '{escaped}' -m fill >/dev/null 2>&1 &"
    );
    let _ = Command::new("/bin/sh").args(["-c", &cmd]).spawn();
}

fn get_volume_pct() -> (f64, bool) {
    let Ok(out) = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
    else {
        return (50.0, false);
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let muted = text.contains("[MUTED]");
    let pct = text
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.parse::<f64>().ok())
        .map(|v| (v * 100.0).clamp(0.0, 100.0))
        .unwrap_or(50.0);
    (pct, muted)
}

fn read_mem_total() -> String {
    let raw = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let kb: f64 = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0);
            return format!("{:.1} GiB", kb / (1024.0 * 1024.0));
        }
    }
    "Unknown".into()
}

fn read_hw_model() -> String {
    let vendor = fs::read_to_string("/sys/devices/virtual/dmi/id/sys_vendor")
        .unwrap_or_default()
        .trim()
        .to_string();
    let prod = fs::read_to_string("/sys/devices/virtual/dmi/id/product_name")
        .unwrap_or_default()
        .trim()
        .to_string();
    let combined = format!("{vendor} {prod}").trim().to_string();
    if combined.is_empty() {
        "x86_64 PC".into()
    } else {
        combined
    }
}

fn read_uname(flag: &str) -> String {
    Command::new("uname")
        .arg(flag)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|_| "Unknown".into())
}

fn image_from_png(bytes: &'static [u8], size: i32) -> Image {
    let img = Image::new();
    img.set_pixel_size(size);
    if let Ok(tex) = gdk::Texture::from_bytes(&glib::Bytes::from_static(bytes)) {
        img.set_paintable(Some(&tex));
    }
    img
}

fn make_nav_button(icon_name: &str, title: &str) -> Button {
    let btn = Button::new();
    btn.add_css_class("nav-btn");
    let row = GtkBox::new(Orientation::Horizontal, 10);
    let ic = Image::from_icon_name(icon_name);
    ic.set_pixel_size(16);
    let lbl = Label::new(Some(title));
    lbl.set_halign(Align::Start);
    row.append(&ic);
    row.append(&lbl);
    btn.set_child(Some(&row));
    btn
}

fn make_field_card(label: &str, value: &str) -> GtkBox {
    let card = GtkBox::new(Orientation::Vertical, 2);
    card.add_css_class("field-card");
    let k = Label::new(Some(label));
    k.add_css_class("field-label");
    k.set_halign(Align::Start);
    let v = Label::new(Some(value));
    v.add_css_class("field-value");
    v.set_halign(Align::Start);
    v.set_selectable(true);
    card.append(&k);
    card.append(&v);
    card
}

fn make_theme_card(title: &str, is_dark: bool) -> Button {
    let btn = Button::new();
    btn.add_css_class("theme-card");
    btn.set_hexpand(false);
    btn.set_size_request(156, -1);

    let vbox = GtkBox::new(Orientation::Vertical, 8);
    let screen = GtkBox::new(Orientation::Vertical, 0);
    screen.add_css_class(if is_dark {
        "mini-screen-dark"
    } else {
        "mini-screen-light"
    });
    screen.set_valign(Align::Center);

    let mini_win = GtkBox::new(Orientation::Vertical, 6);
    mini_win.add_css_class(if is_dark {
        "mini-win-dark"
    } else {
        "mini-win-light"
    });

    let dots = GtkBox::new(Orientation::Horizontal, 4);
    for cls in ["mini-dot-r", "mini-dot-y", "mini-dot-g"] {
        let d = GtkBox::new(Orientation::Horizontal, 0);
        d.add_css_class(cls);
        dots.append(&d);
    }
    mini_win.append(&dots);

    let line1 = GtkBox::new(Orientation::Horizontal, 0);
    line1.add_css_class(if is_dark {
        "mini-line-dark"
    } else {
        "mini-line-light"
    });
    line1.set_margin_top(4);
    let line2 = GtkBox::new(Orientation::Horizontal, 0);
    line2.add_css_class(if is_dark {
        "mini-line-dark"
    } else {
        "mini-line-light"
    });
    line2.set_margin_end(28);
    mini_win.append(&line1);
    mini_win.append(&line2);

    screen.append(&mini_win);

    let lbl = Label::new(Some(title));
    lbl.add_css_class("theme-name");
    lbl.set_halign(Align::Center);

    vbox.append(&screen);
    vbox.append(&lbl);
    btn.set_child(Some(&vbox));
    btn
}

fn wrap_scroll(page: &GtkBox) -> ScrolledWindow {
    let scroll = ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_hexpand(true);
    scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
    scroll.set_child(Some(page));
    scroll
}

fn wayfire_ini_path() -> PathBuf {
    config_home().join("wayfire.ini")
}

fn read_drm_outputs() -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            let p = entry.path();
            let fname = entry.file_name().to_string_lossy().to_string();
            let Some((_, conn)) = fname.split_once('-') else {
                continue;
            };
            if fs::read_to_string(p.join("status"))
                .map(|s| s.trim() == "connected")
                .unwrap_or(false)
            {
                let mut modes = Vec::new();
                if let Ok(m_txt) = fs::read_to_string(p.join("modes")) {
                    for line in m_txt.lines() {
                        let m = line.trim().to_string();
                        if !m.is_empty() && !modes.contains(&m) {
                            modes.push(m);
                        }
                        if modes.len() >= 8 {
                            break;
                        }
                    }
                }
                if modes.is_empty() {
                    modes = vec![
                        "1920x1080".into(),
                        "1600x900".into(),
                        "1280x720".into(),
                    ];
                }
                out.push((conn.to_string(), modes));
            }
        }
    }
    if out.is_empty() {
        out.push((
            "Virtual-1".into(),
            vec!["1920x1080".into(), "1600x900".into(), "1280x720".into()],
        ));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn read_wayfire_output(name: &str) -> (String, String, String) {
    let section = format!("[output:{name}]");
    let mut mode = String::new();
    let mut scale = "1.0".to_string();
    let mut transform = "normal".to_string();
    if let Ok(txt) = fs::read_to_string(wayfire_ini_path()) {
        let mut in_sec = false;
        for line in txt.lines() {
            let t = line.trim();
            if t.starts_with('[') && t.ends_with(']') {
                in_sec = t == section;
                continue;
            }
            if in_sec {
                if let Some((k, v)) = t.split_once('=') {
                    let val = v.trim().to_string();
                    match k.trim() {
                        "mode" => mode = val.split('@').next().unwrap_or(&val).to_string(),
                        "scale" => scale = val,
                        "transform" => transform = val,
                        _ => {}
                    }
                }
            }
        }
    }
    (mode, scale, transform)
}

fn write_wayfire_output(name: &str, mode: &str, scale: &str, transform: &str) {
    let path = wayfire_ini_path();
    let section = format!("[output:{name}]");
    let existing = fs::read_to_string(&path).unwrap_or_default();
    let mut out_lines: Vec<String> = Vec::new();
    let mut in_sec = false;
    let mut found = false;

    for line in existing.lines() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            if in_sec {
                in_sec = false;
            }
            if t == section {
                in_sec = true;
                found = true;
                out_lines.push(section.clone());
                if !mode.is_empty() {
                    out_lines.push(format!("mode = {mode}"));
                }
                out_lines.push(format!("scale = {scale}"));
                out_lines.push(format!("transform = {transform}"));
                continue;
            }
        }
        if !in_sec {
            out_lines.push(line.to_string());
        }
    }

    if !found {
        if !out_lines.is_empty() && !out_lines.last().unwrap().is_empty() {
            out_lines.push(String::new());
        }
        out_lines.push(section);
        if !mode.is_empty() {
            out_lines.push(format!("mode = {mode}"));
        }
        out_lines.push(format!("scale = {scale}"));
        out_lines.push(format!("transform = {transform}"));
    }

    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, out_lines.join("\n") + "\n");
}

fn find_backlight() -> Option<(PathBuf, u32, u32)> {
    let entries = fs::read_dir("/sys/class/backlight").ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if let (Ok(max_s), Ok(cur_s)) = (
            fs::read_to_string(p.join("max_brightness")),
            fs::read_to_string(p.join("brightness")),
        ) {
            if let (Ok(max), Ok(cur)) = (max_s.trim().parse::<u32>(), cur_s.trim().parse::<u32>()) {
                if max > 0 {
                    let pct = ((cur * 100 + max / 2) / max).clamp(1, 100);
                    return Some((p, max, pct));
                }
            }
        }
    }
    None
}

fn make_setting_row(title: &str, subtitle: &str) -> (GtkBox, GtkBox) {
    let row = GtkBox::new(Orientation::Horizontal, 16);
    row.add_css_class("settings-row");
    row.set_valign(Align::Center);

    let left = GtkBox::new(Orientation::Vertical, 2);
    left.set_hexpand(true);
    left.set_valign(Align::Center);
    let t = Label::new(Some(title));
    t.add_css_class("row-title");
    t.set_halign(Align::Start);
    let s = Label::new(Some(subtitle));
    s.add_css_class("row-sub");
    s.set_halign(Align::Start);
    left.append(&t);
    left.append(&s);

    row.append(&left);
    (row, left)
}

fn make_row_sep() -> gtk4::Separator {
    let sep = gtk4::Separator::new(Orientation::Horizontal);
    sep.add_css_class("settings-sep");
    sep
}

fn build_display_page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 16);
    page.add_css_class("content-pane");
    page.set_valign(Align::Start);

    for (out_name, modes) in read_drm_outputs() {
        let (cur_mode, cur_scale, cur_rot) = read_wayfire_output(&out_name);
        let active_mode = Rc::new(RefCell::new(if cur_mode.is_empty() {
            modes.first().cloned().unwrap_or_default()
        } else {
            cur_mode
        }));
        let active_scale = Rc::new(RefCell::new(cur_scale));
        let active_rot = Rc::new(RefCell::new(cur_rot));

        // Centered monitor mockup preview (macOS style)
        let mockup_wrap = GtkBox::new(Orientation::Vertical, 0);
        mockup_wrap.add_css_class("display-mockup-wrap");
        mockup_wrap.set_halign(Align::Center);
        mockup_wrap.set_valign(Align::Start);
        mockup_wrap.set_vexpand(false);

        let mockup = GtkBox::new(Orientation::Vertical, 4);
        mockup.add_css_class("display-mockup");
        mockup.set_valign(Align::Center);
        mockup.set_halign(Align::Center);
        mockup.set_vexpand(false);
        let inner = GtkBox::new(Orientation::Vertical, 4);
        inner.set_valign(Align::Center);
        inner.set_vexpand(false);
        inner.set_halign(Align::Center);
        let m_name = Label::new(Some(&out_name));
        m_name.add_css_class("display-mockup-name");
        let m_meta = Label::new(Some(&format!(
            "{}  •  {}×",
            active_mode.borrow(),
            active_scale.borrow()
        )));
        m_meta.add_css_class("display-mockup-meta");
        inner.append(&m_name);
        inner.append(&m_meta);
        mockup.append(&inner);

        let neck = GtkBox::new(Orientation::Horizontal, 0);
        neck.add_css_class("display-stand-neck");
        neck.set_halign(Align::Center);
        let base = GtkBox::new(Orientation::Horizontal, 0);
        base.add_css_class("display-stand-base");
        base.set_halign(Align::Center);

        mockup_wrap.append(&mockup);
        mockup_wrap.append(&neck);
        mockup_wrap.append(&base);
        page.append(&mockup_wrap);

        // Grouped settings card
        let group = GtkBox::new(Orientation::Vertical, 0);
        group.add_css_class("settings-group");

        // 1. Resolution row (compact DropDown)
        let (res_row, _) = make_setting_row("Resolution", "Choose display output mode");
        let mode_refs: Vec<&str> = modes.iter().map(|s| s.as_str()).collect();
        let str_list = gtk4::StringList::new(&mode_refs);
        let dropdown = gtk4::DropDown::new(Some(str_list), gtk4::Expression::NONE);
        dropdown.add_css_class("display-dropdown");
        dropdown.set_valign(Align::Center);
        if let Some(pos) = modes.iter().position(|m| m == &*active_mode.borrow()) {
            dropdown.set_selected(pos as u32);
        }
        {
            let modes_c = modes.clone();
            let am = Rc::clone(&active_mode);
            let asc = Rc::clone(&active_scale);
            let arot = Rc::clone(&active_rot);
            let oname = out_name.clone();
            let meta_c = m_meta.clone();
            dropdown.connect_selected_notify(move |dd| {
                let idx = dd.selected() as usize;
                if let Some(m) = modes_c.get(idx) {
                    *am.borrow_mut() = m.clone();
                    write_wayfire_output(&oname, m, &asc.borrow(), &arot.borrow());
                    meta_c.set_text(&format!("{m}  •  {}×", asc.borrow()));
                }
            });
        }
        res_row.append(&dropdown);
        group.append(&res_row);
        group.append(&make_row_sep());

        // 2. Scale row (segmented control)
        let (scale_row, _) = make_setting_row("Scale", "Adjust text and interface size");
        let scale_track = GtkBox::new(Orientation::Horizontal, 2);
        scale_track.add_css_class("seg-track");
        scale_track.set_valign(Align::Center);
        let scale_btns: Rc<RefCell<Vec<(String, Button)>>> = Rc::new(RefCell::new(Vec::new()));
        for s in ["1.0", "1.25", "1.5", "2.0"] {
            let b = Button::with_label(&format!("{s}×"));
            b.add_css_class("seg-btn");
            if s == active_scale.borrow().as_str() {
                b.add_css_class("active");
            }
            scale_track.append(&b);
            scale_btns.borrow_mut().push((s.to_string(), b));
        }
        for (s, b) in scale_btns.borrow().iter() {
            let target = s.clone();
            let all = Rc::clone(&scale_btns);
            let am = Rc::clone(&active_mode);
            let asc = Rc::clone(&active_scale);
            let arot = Rc::clone(&active_rot);
            let oname = out_name.clone();
            let meta_c = m_meta.clone();
            b.connect_clicked(move |_| {
                *asc.borrow_mut() = target.clone();
                write_wayfire_output(&oname, &am.borrow(), &target, &arot.borrow());
                meta_c.set_text(&format!("{}  •  {target}×", am.borrow()));
                for (n, btn) in all.borrow().iter() {
                    if n == &target {
                        btn.add_css_class("active");
                    } else {
                        btn.remove_css_class("active");
                    }
                }
            });
        }
        scale_row.append(&scale_track);
        group.append(&scale_row);
        group.append(&make_row_sep());

        // 3. Orientation row (segmented control)
        let (rot_row, _) = make_setting_row("Orientation", "Rotate the display output");
        let rot_track = GtkBox::new(Orientation::Horizontal, 2);
        rot_track.add_css_class("seg-track");
        rot_track.set_valign(Align::Center);
        let rot_btns: Rc<RefCell<Vec<(String, Button)>>> = Rc::new(RefCell::new(Vec::new()));
        for (val, label) in [
            ("normal", "Standard"),
            ("90", "90°"),
            ("180", "180°"),
            ("270", "270°"),
        ] {
            let b = Button::with_label(label);
            b.add_css_class("seg-btn");
            if val == active_rot.borrow().as_str() {
                b.add_css_class("active");
            }
            rot_track.append(&b);
            rot_btns.borrow_mut().push((val.to_string(), b));
        }
        for (val, b) in rot_btns.borrow().iter() {
            let target = val.clone();
            let all = Rc::clone(&rot_btns);
            let am = Rc::clone(&active_mode);
            let asc = Rc::clone(&active_scale);
            let arot = Rc::clone(&active_rot);
            let oname = out_name.clone();
            b.connect_clicked(move |_| {
                *arot.borrow_mut() = target.clone();
                write_wayfire_output(&oname, &am.borrow(), &asc.borrow(), &target);
                for (n, btn) in all.borrow().iter() {
                    if n == &target {
                        btn.add_css_class("active");
                    } else {
                        btn.remove_css_class("active");
                    }
                }
            });
        }
        rot_row.append(&rot_track);
        group.append(&rot_row);

        page.append(&group);
    }

    // Brightness card (matching clean row layout)
    let bl_group = GtkBox::new(Orientation::Vertical, 0);
    bl_group.add_css_class("settings-group");
    if let Some((bl_path, bl_max, bl_pct)) = find_backlight() {
        let (bl_row, _) = make_setting_row("Brightness", "Adjust built-in display backlight");
        let ctrl = GtkBox::new(Orientation::Horizontal, 10);
        ctrl.set_valign(Align::Center);
        let scale = Scale::with_range(Orientation::Horizontal, 1.0, 100.0, 1.0);
        scale.add_css_class("slick-scale");
        scale.set_size_request(180, -1);
        scale.set_value(bl_pct as f64);
        let bl_val = Label::new(Some(&format!("{bl_pct}%")));
        bl_val.add_css_class("row-sub");
        bl_val.set_width_chars(4);
        let bl_val_c = bl_val.clone();
        scale.connect_value_changed(move |s| {
            let pct = s.value().round() as u32;
            bl_val_c.set_text(&format!("{pct}%"));
            let raw = ((pct * bl_max + 50) / 100).max(1);
            let p_str = bl_path.to_string_lossy();
            let cmd = format!(
                "echo {raw} | tee '{p_str}/brightness' >/dev/null 2>&1 || echo {raw} | doas tee '{p_str}/brightness' >/dev/null 2>&1"
            );
            let _ = Command::new("sh").args(["-c", &cmd]).spawn();
        });
        ctrl.append(&scale);
        ctrl.append(&bl_val);
        bl_row.append(&ctrl);
        bl_group.append(&bl_row);
    } else {
        let (bl_row, _) = make_setting_row("Brightness", "No laptop backlight device detected");
        let na = Label::new(Some("N/A"));
        na.add_css_class("row-sub");
        na.set_valign(Align::Center);
        bl_row.append(&na);
        bl_group.append(&bl_row);
    }
    page.append(&bl_group);

    page
}

fn read_current_timezone() -> String {
    if let Ok(out) = Command::new("timedatectl")
        .args(["show", "-p", "Timezone", "--value"])
        .output()
    {
        let tz = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !tz.is_empty() {
            return tz;
        }
    }
    if let Ok(link) = fs::read_link("/etc/localtime") {
        let s = link.to_string_lossy();
        if let Some((_, tz)) = s.split_once("zoneinfo/") {
            return tz.to_string();
        }
    }
    "UTC".to_string()
}

fn read_ntp_enabled() -> bool {
    Command::new("timedatectl")
        .args(["show", "-p", "NTP", "--value"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "yes")
        .unwrap_or(false)
}

fn read_clock_format() -> String {
    match fs::read_to_string(config_home().join("slickos/clock_format"))
        .unwrap_or_default()
        .trim()
    {
        "12h" => "12h".to_string(),
        _ => "24h".to_string(),
    }
}

fn format_now(fmt: &str) -> (String, String) {
    let time_fmt = if fmt == "12h" { "%I:%M:%S %p" } else { "%H:%M:%S" };
    let t = Command::new("date")
        .arg(format!("+{time_fmt}"))
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|_| "--:--:--".to_string());
    let d = Command::new("date")
        .arg("+%A, %d %B %Y")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    (t, d)
}

fn build_datetime_page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 16);
    page.add_css_class("content-pane");
    page.set_valign(Align::Start);

    let cur_fmt = Rc::new(RefCell::new(read_clock_format()));
    let cur_tz = Rc::new(RefCell::new(read_current_timezone()));

    // Live clock header card
    let clock_card = GtkBox::new(Orientation::Vertical, 4);
    clock_card.add_css_class("settings-group");
    clock_card.set_halign(Align::Fill);
    let clock_inner = GtkBox::new(Orientation::Vertical, 4);
    clock_inner.set_margin_top(14);
    clock_inner.set_margin_bottom(14);
    clock_inner.set_halign(Align::Center);

    let (t_str, d_str) = format_now(&cur_fmt.borrow());
    let time_lbl = Label::new(Some(&t_str));
    time_lbl.add_css_class("about-brand-title");
    let date_lbl = Label::new(Some(&format!("{d_str}  •  {}", cur_tz.borrow())));
    date_lbl.add_css_class("row-sub");
    clock_inner.append(&time_lbl);
    clock_inner.append(&date_lbl);
    clock_card.append(&clock_inner);
    page.append(&clock_card);

    // Grouped settings card
    let group = GtkBox::new(Orientation::Vertical, 0);
    group.add_css_class("settings-group");

    // 1. Timezone row
    let (tz_row, _) = make_setting_row("Time Zone", "Select your local time zone");
    let mut zones: Vec<String> = [
        "UTC",
        "Europe/Warsaw",
        "Europe/London",
        "Europe/Berlin",
        "Europe/Paris",
        "Europe/Madrid",
        "Europe/Rome",
        "Europe/Prague",
        "Europe/Kyiv",
        "America/New_York",
        "America/Chicago",
        "America/Denver",
        "America/Los_Angeles",
        "America/Toronto",
        "America/Sao_Paulo",
        "Asia/Tokyo",
        "Asia/Seoul",
        "Asia/Shanghai",
        "Asia/Singapore",
        "Australia/Sydney",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if !zones.contains(&cur_tz.borrow()) {
        zones.insert(0, cur_tz.borrow().clone());
    }
    let zone_refs: Vec<&str> = zones.iter().map(|s| s.as_str()).collect();
    let tz_list = gtk4::StringList::new(&zone_refs);
    let tz_dd = gtk4::DropDown::new(Some(tz_list), gtk4::Expression::NONE);
    tz_dd.add_css_class("display-dropdown");
    tz_dd.set_valign(Align::Center);
    if let Some(pos) = zones.iter().position(|z| z == &*cur_tz.borrow()) {
        tz_dd.set_selected(pos as u32);
    }
    {
        let zones_c = zones.clone();
        let tz_state = Rc::clone(&cur_tz);
        let fmt_c = Rc::clone(&cur_fmt);
        let tl = time_lbl.clone();
        let dl = date_lbl.clone();
        tz_dd.connect_selected_notify(move |dd| {
            let idx = dd.selected() as usize;
            if let Some(z) = zones_c.get(idx) {
                *tz_state.borrow_mut() = z.clone();
                let z_esc = z.replace('\'', "'\\''");
                let cmd = format!(
                    "doas timedatectl set-timezone '{z_esc}' >/dev/null 2>&1 || doas ln -sf '/usr/share/zoneinfo/{z_esc}' /etc/localtime"
                );
                let _ = Command::new("sh").args(["-c", &cmd]).status();
                let (t, d) = format_now(&fmt_c.borrow());
                tl.set_text(&t);
                dl.set_text(&format!("{d}  •  {z}"));
            }
        });
    }
    tz_row.append(&tz_dd);
    group.append(&tz_row);
    group.append(&make_row_sep());

    // 2. Automatic time (NTP) row
    let (ntp_row, _) = make_setting_row("Automatic Time", "Sync clock using network time (NTP)");
    let ntp_track = GtkBox::new(Orientation::Horizontal, 2);
    ntp_track.add_css_class("seg-track");
    ntp_track.set_valign(Align::Center);
    let ntp_on = read_ntp_enabled();
    let ntp_off_btn = Button::with_label("Off");
    ntp_off_btn.add_css_class("seg-btn");
    let ntp_on_btn = Button::with_label("On");
    ntp_on_btn.add_css_class("seg-btn");
    if ntp_on {
        ntp_on_btn.add_css_class("active");
    } else {
        ntp_off_btn.add_css_class("active");
    }
    {
        let on_c = ntp_on_btn.clone();
        let off_c = ntp_off_btn.clone();
        ntp_off_btn.connect_clicked(move |_| {
            let _ = Command::new("doas")
                .args(["timedatectl", "set-ntp", "false"])
                .spawn();
            off_c.add_css_class("active");
            on_c.remove_css_class("active");
        });
    }
    {
        let on_c = ntp_on_btn.clone();
        let off_c = ntp_off_btn.clone();
        ntp_on_btn.connect_clicked(move |_| {
            let _ = Command::new("doas")
                .args(["timedatectl", "set-ntp", "true"])
                .spawn();
            on_c.add_css_class("active");
            off_c.remove_css_class("active");
        });
    }
    ntp_track.append(&ntp_off_btn);
    ntp_track.append(&ntp_on_btn);
    ntp_row.append(&ntp_track);
    group.append(&ntp_row);
    group.append(&make_row_sep());

    // 3. Time format (24h / 12h) row
    let (fmt_row, _) = make_setting_row("Time Format", "Choose 24-hour or 12-hour clock");
    let fmt_track = GtkBox::new(Orientation::Horizontal, 2);
    fmt_track.add_css_class("seg-track");
    fmt_track.set_valign(Align::Center);
    let btn_24 = Button::with_label("24-hour");
    btn_24.add_css_class("seg-btn");
    let btn_12 = Button::with_label("12-hour");
    btn_12.add_css_class("seg-btn");
    if cur_fmt.borrow().as_str() == "12h" {
        btn_12.add_css_class("active");
    } else {
        btn_24.add_css_class("active");
    }
    {
        let f_c = Rc::clone(&cur_fmt);
        let tz_c = Rc::clone(&cur_tz);
        let b24 = btn_24.clone();
        let b12 = btn_12.clone();
        let tl = time_lbl.clone();
        let dl = date_lbl.clone();
        btn_24.connect_clicked(move |_| {
            *f_c.borrow_mut() = "24h".to_string();
            let dir = config_home().join("slickos");
            let _ = fs::create_dir_all(&dir);
            let _ = fs::write(dir.join("clock_format"), "24h\n");
            b24.add_css_class("active");
            b12.remove_css_class("active");
            let (t, d) = format_now("24h");
            tl.set_text(&t);
            dl.set_text(&format!("{d}  •  {}", tz_c.borrow()));
        });
    }
    {
        let f_c = Rc::clone(&cur_fmt);
        let tz_c = Rc::clone(&cur_tz);
        let b24 = btn_24.clone();
        let b12 = btn_12.clone();
        let tl = time_lbl.clone();
        let dl = date_lbl.clone();
        btn_12.connect_clicked(move |_| {
            *f_c.borrow_mut() = "12h".to_string();
            let dir = config_home().join("slickos");
            let _ = fs::create_dir_all(&dir);
            let _ = fs::write(dir.join("clock_format"), "12h\n");
            b12.add_css_class("active");
            b24.remove_css_class("active");
            let (t, d) = format_now("12h");
            tl.set_text(&t);
            dl.set_text(&format!("{d}  •  {}", tz_c.borrow()));
        });
    }
    fmt_track.append(&btn_24);
    fmt_track.append(&btn_12);
    fmt_row.append(&fmt_track);
    group.append(&fmt_row);

    page.append(&group);

    // Tick live clock every second while visible
    let tl_w = time_lbl.downgrade();
    let dl_w = date_lbl.downgrade();
    glib::timeout_add_seconds_local(1, move || {
        let (Some(tl), Some(dl)) = (tl_w.upgrade(), dl_w.upgrade()) else {
            return glib::ControlFlow::Break;
        };
        let (t, d) = format_now(&cur_fmt.borrow());
        tl.set_text(&t);
        dl.set_text(&format!("{d}  •  {}", cur_tz.borrow()));
        glib::ControlFlow::Continue
    });

    page
}

fn wayfire_config_path() -> PathBuf {
    config_home().join("wayfire.ini")
}

fn get_wayfire_input_key(key: &str) -> Option<String> {
    let content = fs::read_to_string(wayfire_config_path()).ok()?;
    let mut in_input = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_input = trimmed == "[input]";
            continue;
        }
        if in_input {
            if let Some((k, v)) = trimmed.split_once('=') {
                if k.trim() == key {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

fn set_wayfire_input_key(key: &str, value: &str) {
    let path = wayfire_config_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let content = fs::read_to_string(&path).unwrap_or_default();
    let new_line = format!("{key} = {value}");
    let mut out: Vec<String> = Vec::new();
    let mut in_input = false;
    let mut found_section = false;
    let mut updated = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_input && !updated {
                out.push(new_line.clone());
                updated = true;
            }
            in_input = trimmed == "[input]";
            if in_input {
                found_section = true;
            }
            out.push(line.to_string());
            continue;
        }
        if in_input {
            if let Some((k, _)) = trimmed.split_once('=') {
                if k.trim() == key {
                    if !value.is_empty() {
                        out.push(new_line.clone());
                    }
                    updated = true;
                    continue;
                }
            }
        }
        out.push(line.to_string());
    }

    if in_input && !updated && !value.is_empty() {
        out.push(new_line.clone());
        updated = true;
    }
    if !found_section && !value.is_empty() {
        if !out.is_empty() && !out.last().is_some_and(|l| l.is_empty()) {
            out.push(String::new());
        }
        out.push("[input]".to_string());
        out.push(new_line);
    } else if !updated && value.is_empty() {
        // Nothing to remove.
    }

    let final_text = format!("{}\n", out.join("\n"));
    let tmp = path.with_extension("ini.tmp");
    if fs::write(&tmp, &final_text).is_ok() {
        let _ = fs::rename(&tmp, &path);
    } else {
        let _ = fs::write(&path, &final_text);
    }
}

fn build_keyboard_page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 16);
    page.add_css_class("content-pane");
    page.set_valign(Align::Start);

    // Grouped keyboard settings card
    let group = GtkBox::new(Orientation::Vertical, 0);
    group.add_css_class("settings-group");

    // 1. Keyboard layout
    let (layout_row, _) = make_setting_row("Keyboard Layout", "Active XKB layout in Wayfire");
    let cur_layout = get_wayfire_input_key("xkb_layout").unwrap_or_else(|| "pl".to_string());
    let mut layouts: Vec<(String, String)> = [
        ("pl", "Polish (pl)"),
        ("us", "English US (us)"),
        ("gb", "English UK (gb)"),
        ("de", "German (de)"),
        ("fr", "French (fr)"),
        ("es", "Spanish (es)"),
        ("it", "Italian (it)"),
        ("cs", "Czech (cs)"),
        ("uk", "Ukrainian (uk)"),
        ("ru", "Russian (ru)"),
        ("se", "Swedish (se)"),
        ("no", "Norwegian (no)"),
        ("dk", "Danish (dk)"),
        ("fi", "Finnish (fi)"),
        ("nl", "Dutch (nl)"),
        ("pt", "Portuguese (pt)"),
        ("jp", "Japanese (jp)"),
        ("kr", "Korean (kr)"),
    ]
    .iter()
    .map(|(code, label)| (code.to_string(), label.to_string()))
    .collect();
    if !layouts.iter().any(|(c, _)| c == &cur_layout) {
        layouts.insert(0, (cur_layout.clone(), format!("Custom ({cur_layout})")));
    }
    let layout_labels: Vec<&str> = layouts.iter().map(|(_, l)| l.as_str()).collect();
    let layout_list = gtk4::StringList::new(&layout_labels);
    let layout_dd = gtk4::DropDown::new(Some(layout_list), gtk4::Expression::NONE);
    layout_dd.add_css_class("display-dropdown");
    layout_dd.set_valign(Align::Center);
    if let Some(pos) = layouts.iter().position(|(c, _)| c == &cur_layout) {
        layout_dd.set_selected(pos as u32);
    }
    {
        let layouts_c = layouts.clone();
        layout_dd.connect_selected_notify(move |dd| {
            let idx = dd.selected() as usize;
            if let Some((code, _)) = layouts_c.get(idx) {
                set_wayfire_input_key("xkb_layout", code);
            }
        });
    }
    layout_row.append(&layout_dd);
    group.append(&layout_row);
    group.append(&make_row_sep());

    // 2. Repeat delay
    let (delay_row, _) = make_setting_row("Repeat Delay", "Delay before a held key starts repeating");
    let delay_track = GtkBox::new(Orientation::Horizontal, 2);
    delay_track.add_css_class("seg-track");
    delay_track.set_valign(Align::Center);
    let cur_delay = get_wayfire_input_key("kb_repeat_delay")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(400);
    let delay_opts: &[(u32, &str)] = &[
        (250, "250 ms"),
        (400, "400 ms"),
        (600, "600 ms"),
        (800, "800 ms"),
    ];
    let delay_btns: Vec<(u32, Button)> = delay_opts
        .iter()
        .map(|&(ms, label)| {
            let btn = Button::with_label(label);
            btn.add_css_class("seg-btn");
            if ms == cur_delay {
                btn.add_css_class("active");
            }
            (ms, btn)
        })
        .collect();
    for (ms, btn) in &delay_btns {
        let all = delay_btns.clone();
        let ms_val = *ms;
        btn.connect_clicked(move |_| {
            set_wayfire_input_key("kb_repeat_delay", &ms_val.to_string());
            for (v, b) in &all {
                if *v == ms_val {
                    b.add_css_class("active");
                } else {
                    b.remove_css_class("active");
                }
            }
        });
        delay_track.append(btn);
    }
    delay_row.append(&delay_track);
    group.append(&delay_row);
    group.append(&make_row_sep());

    // 3. Repeat rate
    let (rate_row, _) = make_setting_row("Repeat Rate", "Characters repeated per second");
    let rate_track = GtkBox::new(Orientation::Horizontal, 2);
    rate_track.add_css_class("seg-track");
    rate_track.set_valign(Align::Center);
    let cur_rate = get_wayfire_input_key("kb_repeat_rate")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(35);
    let rate_opts: &[(u32, &str)] = &[(20, "20/s"), (35, "35/s"), (50, "50/s"), (75, "75/s")];
    let rate_btns: Vec<(u32, Button)> = rate_opts
        .iter()
        .map(|&(rate, label)| {
            let btn = Button::with_label(label);
            btn.add_css_class("seg-btn");
            if rate == cur_rate {
                btn.add_css_class("active");
            }
            (rate, btn)
        })
        .collect();
    for (rate, btn) in &rate_btns {
        let all = rate_btns.clone();
        let rate_val = *rate;
        btn.connect_clicked(move |_| {
            set_wayfire_input_key("kb_repeat_rate", &rate_val.to_string());
            for (v, b) in &all {
                if *v == rate_val {
                    b.add_css_class("active");
                } else {
                    b.remove_css_class("active");
                }
            }
        });
        rate_track.append(btn);
    }
    rate_row.append(&rate_track);
    group.append(&rate_row);
    group.append(&make_row_sep());

    // 4. Num Lock on startup
    let (num_row, _) = make_setting_row("Num Lock on Startup", "Enable Num Lock when session starts");
    let num_track = GtkBox::new(Orientation::Horizontal, 2);
    num_track.add_css_class("seg-track");
    num_track.set_valign(Align::Center);
    let num_on = get_wayfire_input_key("kb_numlock_default_state")
        .is_some_and(|v| v.eq_ignore_ascii_case("true"));
    let num_off_btn = Button::with_label("Off");
    num_off_btn.add_css_class("seg-btn");
    let num_on_btn = Button::with_label("On");
    num_on_btn.add_css_class("seg-btn");
    if num_on {
        num_on_btn.add_css_class("active");
    } else {
        num_off_btn.add_css_class("active");
    }
    {
        let on_c = num_on_btn.clone();
        let off_c = num_off_btn.clone();
        num_off_btn.connect_clicked(move |_| {
            set_wayfire_input_key("kb_numlock_default_state", "false");
            off_c.add_css_class("active");
            on_c.remove_css_class("active");
        });
    }
    {
        let on_c = num_on_btn.clone();
        let off_c = num_off_btn.clone();
        num_on_btn.connect_clicked(move |_| {
            set_wayfire_input_key("kb_numlock_default_state", "true");
            on_c.add_css_class("active");
            off_c.remove_css_class("active");
        });
    }
    num_track.append(&num_off_btn);
    num_track.append(&num_on_btn);
    num_row.append(&num_track);
    group.append(&num_row);

    page.append(&group);

    // Test area card
    let test_card = GtkBox::new(Orientation::Vertical, 8);
    test_card.add_css_class("settings-group");
    let test_inner = GtkBox::new(Orientation::Vertical, 6);
    test_inner.set_margin_top(12);
    test_inner.set_margin_bottom(12);
    test_inner.set_margin_start(16);
    test_inner.set_margin_end(16);
    let test_lbl = Label::new(Some("Test Keyboard"));
    test_lbl.add_css_class("field-label");
    test_lbl.set_halign(Align::Start);
    let test_entry = Entry::new();
    test_entry.set_placeholder_text(Some("Type here to test layout and repeat rate..."));
    test_entry.add_css_class("field-entry");
    test_inner.append(&test_lbl);
    test_inner.append(&test_entry);
    test_card.append(&test_inner);
    page.append(&test_card);

    page
}

fn idle_conf_path() -> PathBuf {
    config_home().join("slickos").join("idle.conf")
}

fn read_idle_conf() -> (u64, u64, u64) {
    let mut dpms = 300;
    let mut lock = 600;
    let mut suspend = 0;
    if let Ok(txt) = fs::read_to_string(idle_conf_path()) {
        for line in txt.lines() {
            if let Some((k, v)) = line.split_once('=') {
                if let Ok(val) = v.trim().parse::<u64>() {
                    match k.trim() {
                        "dpms" => dpms = val,
                        "lock" => lock = val,
                        "suspend" => suspend = val,
                        _ => {}
                    }
                }
            }
        }
    }
    (dpms, lock, suspend)
}

fn write_idle_conf(dpms: u64, lock: u64, suspend: u64) {
    let path = idle_conf_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let body = format!("dpms = {dpms}\nlock = {lock}\nsuspend = {suspend}\n");
    let tmp = path.with_extension("conf.tmp");
    if fs::write(&tmp, &body).is_ok() {
        let _ = fs::rename(&tmp, &path);
    } else {
        let _ = fs::write(&path, &body);
    }
    let _ = Command::new("sh")
        .args([
            "-c",
            "pkill -x slick-idle >/dev/null 2>&1; sleep 0.1; nohup slick-idle >/dev/null 2>&1 &",
        ])
        .spawn();
}

fn format_idle_secs(secs: u64) -> String {
    if secs == 0 {
        "Never".to_string()
    } else if secs % 3600 == 0 {
        let h = secs / 3600;
        if h == 1 {
            "1 hour".to_string()
        } else {
            format!("{h} hours")
        }
    } else if secs % 60 == 0 {
        format!("{} min", secs / 60)
    } else {
        format!("{secs} s")
    }
}

fn make_idle_dropdown(
    presets: &[u64],
    current: u64,
    on_change: impl Fn(u64) + 'static,
) -> gtk4::DropDown {
    let mut vals: Vec<u64> = presets.to_vec();
    if !vals.contains(&current) {
        vals.push(current);
        vals.sort_unstable();
    }
    let labels: Vec<String> = vals.iter().map(|&s| format_idle_secs(s)).collect();
    let label_refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
    let model = gtk4::StringList::new(&label_refs);
    let dd = gtk4::DropDown::new(Some(model), gtk4::Expression::NONE);
    dd.add_css_class("display-dropdown");
    dd.set_valign(Align::Center);
    if let Some(pos) = vals.iter().position(|&v| v == current) {
        dd.set_selected(pos as u32);
    }
    dd.connect_selected_notify(move |d| {
        let idx = d.selected() as usize;
        if let Some(&secs) = vals.get(idx) {
            on_change(secs);
        }
    });
    dd
}

fn build_mouse_page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 16);
    page.add_css_class("content-pane");
    page.set_valign(Align::Start);

    let group = GtkBox::new(Orientation::Vertical, 0);
    group.add_css_class("settings-group");

    // 1. Pointer speed
    let (speed_row, _) = make_setting_row("Pointer Speed", "Adjust mouse cursor sensitivity");
    let speed_box = GtkBox::new(Orientation::Horizontal, 10);
    speed_box.set_valign(Align::Center);
    let cur_speed = get_wayfire_input_key("mouse_cursor_speed")
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0)
        .clamp(-1.0, 1.0);
    let speed_lbl = Label::new(Some(&format!("{cur_speed:+.2}")));
    speed_lbl.add_css_class("row-sub");
    speed_lbl.set_width_chars(5);
    let speed_scale = Scale::with_range(Orientation::Horizontal, -1.0, 1.0, 0.05);
    speed_scale.set_value(cur_speed);
    speed_scale.set_draw_value(false);
    speed_scale.set_size_request(180, -1);
    speed_scale.set_valign(Align::Center);
    {
        let lbl = speed_lbl.clone();
        speed_scale.connect_value_changed(move |s| {
            let v = (s.value() * 20.0).round() / 20.0;
            lbl.set_text(&format!("{v:+.2}"));
            set_wayfire_input_key("mouse_cursor_speed", &format!("{v:.2}"));
        });
    }
    speed_box.append(&speed_lbl);
    speed_box.append(&speed_scale);
    speed_row.append(&speed_box);
    group.append(&speed_row);
    group.append(&make_row_sep());

    // 2. Acceleration profile
    let (accel_row, _) = make_setting_row("Acceleration", "Adaptive ramps speed; Flat is 1:1 linear");
    let accel_track = GtkBox::new(Orientation::Horizontal, 2);
    accel_track.add_css_class("seg-track");
    accel_track.set_valign(Align::Center);
    let cur_accel = get_wayfire_input_key("mouse_accel_profile")
        .unwrap_or_else(|| "default".to_string());
    let is_flat = cur_accel.eq_ignore_ascii_case("flat");
    let adapt_btn = Button::with_label("Adaptive");
    adapt_btn.add_css_class("seg-btn");
    let flat_btn = Button::with_label("Flat");
    flat_btn.add_css_class("seg-btn");
    if is_flat {
        flat_btn.add_css_class("active");
    } else {
        adapt_btn.add_css_class("active");
    }
    {
        let a_c = adapt_btn.clone();
        let f_c = flat_btn.clone();
        adapt_btn.connect_clicked(move |_| {
            set_wayfire_input_key("mouse_accel_profile", "default");
            a_c.add_css_class("active");
            f_c.remove_css_class("active");
        });
    }
    {
        let a_c = adapt_btn.clone();
        let f_c = flat_btn.clone();
        flat_btn.connect_clicked(move |_| {
            set_wayfire_input_key("mouse_accel_profile", "flat");
            f_c.add_css_class("active");
            a_c.remove_css_class("active");
        });
    }
    accel_track.append(&adapt_btn);
    accel_track.append(&flat_btn);
    accel_row.append(&accel_track);
    group.append(&accel_row);
    group.append(&make_row_sep());

    // 3. Natural scrolling
    let (nat_row, _) = make_setting_row("Natural Scrolling", "Reverse vertical mouse wheel direction");
    let nat_track = GtkBox::new(Orientation::Horizontal, 2);
    nat_track.add_css_class("seg-track");
    nat_track.set_valign(Align::Center);
    let nat_on = get_wayfire_input_key("mouse_natural_scroll")
        .is_some_and(|v| v.eq_ignore_ascii_case("true"));
    let nat_off_btn = Button::with_label("Off");
    nat_off_btn.add_css_class("seg-btn");
    let nat_on_btn = Button::with_label("On");
    nat_on_btn.add_css_class("seg-btn");
    if nat_on {
        nat_on_btn.add_css_class("active");
    } else {
        nat_off_btn.add_css_class("active");
    }
    {
        let on_c = nat_on_btn.clone();
        let off_c = nat_off_btn.clone();
        nat_off_btn.connect_clicked(move |_| {
            set_wayfire_input_key("mouse_natural_scroll", "false");
            off_c.add_css_class("active");
            on_c.remove_css_class("active");
        });
    }
    {
        let on_c = nat_on_btn.clone();
        let off_c = nat_off_btn.clone();
        nat_on_btn.connect_clicked(move |_| {
            set_wayfire_input_key("mouse_natural_scroll", "true");
            on_c.add_css_class("active");
            off_c.remove_css_class("active");
        });
    }
    nat_track.append(&nat_off_btn);
    nat_track.append(&nat_on_btn);
    nat_row.append(&nat_track);
    group.append(&nat_row);

    page.append(&group);
    page
}

fn make_input_bool_row(title: &str, subtitle: &str, key: &'static str, default_on: bool) -> GtkBox {
    let (row, _) = make_setting_row(title, subtitle);
    let track = GtkBox::new(Orientation::Horizontal, 2);
    track.add_css_class("seg-track");
    track.set_valign(Align::Center);
    let is_on = get_wayfire_input_key(key)
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(default_on);
    let off_btn = Button::with_label("Off");
    off_btn.add_css_class("seg-btn");
    let on_btn = Button::with_label("On");
    on_btn.add_css_class("seg-btn");
    if is_on {
        on_btn.add_css_class("active");
    } else {
        off_btn.add_css_class("active");
    }
    {
        let on_c = on_btn.clone();
        let off_c = off_btn.clone();
        off_btn.connect_clicked(move |_| {
            set_wayfire_input_key(key, "false");
            off_c.add_css_class("active");
            on_c.remove_css_class("active");
        });
    }
    {
        let on_c = on_btn.clone();
        let off_c = off_btn.clone();
        on_btn.connect_clicked(move |_| {
            set_wayfire_input_key(key, "true");
            on_c.add_css_class("active");
            off_c.remove_css_class("active");
        });
    }
    track.append(&off_btn);
    track.append(&on_btn);
    row.append(&track);
    row
}

fn build_touchpad_page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 16);
    page.add_css_class("content-pane");
    page.set_valign(Align::Start);

    let group = GtkBox::new(Orientation::Vertical, 0);
    group.add_css_class("settings-group");

    group.append(&make_input_bool_row(
        "Tap to Click",
        "Tap touchpad surface to click",
        "tap_to_click",
        true,
    ));
    group.append(&make_row_sep());

    group.append(&make_input_bool_row(
        "Natural Scrolling",
        "Move content in the same direction as your fingers",
        "natural_scroll",
        false,
    ));
    group.append(&make_row_sep());

    group.append(&make_input_bool_row(
        "Disable While Typing",
        "Ignore accidental touches while typing on keyboard",
        "disable_touchpad_while_typing",
        true,
    ));
    group.append(&make_row_sep());

    group.append(&make_input_bool_row(
        "Disable With Mouse",
        "Turn off touchpad when an external mouse is plugged in",
        "disable_touchpad_while_mouse",
        false,
    ));
    group.append(&make_row_sep());

    // Pointer speed
    let (speed_row, _) = make_setting_row("Pointer Speed", "Adjust touchpad cursor sensitivity");
    let speed_box = GtkBox::new(Orientation::Horizontal, 10);
    speed_box.set_valign(Align::Center);
    let cur_speed = get_wayfire_input_key("touchpad_cursor_speed")
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0)
        .clamp(-1.0, 1.0);
    let speed_lbl = Label::new(Some(&format!("{cur_speed:+.2}")));
    speed_lbl.add_css_class("row-sub");
    speed_lbl.set_width_chars(5);
    let speed_scale = Scale::with_range(Orientation::Horizontal, -1.0, 1.0, 0.05);
    speed_scale.set_value(cur_speed);
    speed_scale.set_draw_value(false);
    speed_scale.set_size_request(180, -1);
    speed_scale.set_valign(Align::Center);
    {
        let lbl = speed_lbl.clone();
        speed_scale.connect_value_changed(move |s| {
            let v = (s.value() * 20.0).round() / 20.0;
            lbl.set_text(&format!("{v:+.2}"));
            set_wayfire_input_key("touchpad_cursor_speed", &format!("{v:.2}"));
        });
    }
    speed_box.append(&speed_lbl);
    speed_box.append(&speed_scale);
    speed_row.append(&speed_box);
    group.append(&speed_row);
    group.append(&make_row_sep());

    // Scroll speed
    let (scroll_row, _) = make_setting_row("Scroll Speed", "Two-finger scrolling speed multiplier");
    let scroll_box = GtkBox::new(Orientation::Horizontal, 10);
    scroll_box.set_valign(Align::Center);
    let cur_scroll = get_wayfire_input_key("touchpad_scroll_speed")
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(1.0)
        .clamp(0.2, 3.0);
    let scroll_lbl = Label::new(Some(&format!("{cur_scroll:.1}x")));
    scroll_lbl.add_css_class("row-sub");
    scroll_lbl.set_width_chars(5);
    let scroll_scale = Scale::with_range(Orientation::Horizontal, 0.2, 3.0, 0.1);
    scroll_scale.set_value(cur_scroll);
    scroll_scale.set_draw_value(false);
    scroll_scale.set_size_request(180, -1);
    scroll_scale.set_valign(Align::Center);
    {
        let lbl = scroll_lbl.clone();
        scroll_scale.connect_value_changed(move |s| {
            let v = (s.value() * 10.0).round() / 10.0;
            lbl.set_text(&format!("{v:.1}x"));
            set_wayfire_input_key("touchpad_scroll_speed", &format!("{v:.1}"));
        });
    }
    scroll_box.append(&scroll_lbl);
    scroll_box.append(&scroll_scale);
    scroll_row.append(&scroll_box);
    group.append(&scroll_row);

    page.append(&group);
    page
}

fn current_username() -> String {
    if let Ok(u) = std::env::var("USER") {
        if !u.trim().is_empty() {
            return u.trim().to_string();
        }
    }
    Command::new("id")
        .arg("-un")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "slick".to_string())
}

fn list_human_users() -> Vec<(String, u32, String, String)> {
    let mut users = Vec::new();
    let Ok(txt) = fs::read_to_string("/etc/passwd") else {
        return users;
    };
    for line in txt.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() < 7 {
            continue;
        }
        let Ok(uid) = parts[2].parse::<u32>() else {
            continue;
        };
        if (1000..65534).contains(&uid) {
            users.push((
                parts[0].to_string(),
                uid,
                parts[5].to_string(),
                parts[6].to_string(),
            ));
        }
    }
    users
}

fn set_user_password(user: &str, password: &str) -> Result<(), String> {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new("doas")
        .arg("chpasswd")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to run doas chpasswd: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let line = format!("{user}:{password}\n");
        stdin
            .write_all(line.as_bytes())
            .map_err(|e| format!("Failed to write password: {e}"))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("Failed waiting for chpasswd: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            "Could not update password".to_string()
        } else {
            err
        })
    }
}

fn is_valid_username(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_lowercase() || first == '_') {
        return false;
    }
    name.len() <= 32
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

fn populate_users_list(list_box: &GtkBox, cur_user: &str, status_lbl: &Label) {
    while let Some(child) = list_box.first_child() {
        list_box.remove(&child);
    }
    let others: Vec<_> = list_human_users()
        .into_iter()
        .filter(|(u, _, _, _)| u != cur_user)
        .collect();
    if others.is_empty() {
        let empty = Label::new(Some("No other local accounts yet"));
        empty.add_css_class("row-sub");
        empty.set_halign(Align::Start);
        empty.set_margin_top(12);
        empty.set_margin_bottom(12);
        empty.set_margin_start(16);
        empty.set_margin_end(16);
        list_box.append(&empty);
        return;
    }
    for (idx, (uname, uid, home, shell)) in others.iter().enumerate() {
        if idx > 0 {
            list_box.append(&make_row_sep());
        }
        let subtitle = format!("UID {uid}  •  {home}  •  {shell}");
        let (row, _) = make_setting_row(uname, &subtitle);
        let del_btn = Button::with_label("Remove");
        del_btn.add_css_class("danger-pill-btn");
        del_btn.set_valign(Align::Center);
        let target = uname.clone();
        let lb_c = list_box.clone();
        let cu_c = cur_user.to_string();
        let st_c = status_lbl.clone();
        del_btn.connect_clicked(move |_| {
            let res = Command::new("doas")
                .args(["userdel", "-r", &target])
                .output();
            st_c.set_visible(true);
            match res {
                Ok(o) if o.status.success() => {
                    st_c.set_text(&format!("Removed user '{target}'"));
                    populate_users_list(&lb_c, &cu_c, &st_c);
                }
                Ok(o) => {
                    let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                    st_c.set_text(&format!("Remove failed: {err}"));
                }
                Err(e) => st_c.set_text(&format!("Remove failed: {e}")),
            }
        });
        row.append(&del_btn);
        list_box.append(&row);
    }
}

fn build_users_page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 16);
    page.add_css_class("content-pane");
    page.set_valign(Align::Start);

    let cur_user = current_username();
    let cur_info = list_human_users()
        .into_iter()
        .find(|(u, _, _, _)| u == &cur_user);

    let status_lbl = Label::new(Some(""));
    status_lbl.add_css_class("row-sub");
    status_lbl.set_halign(Align::Start);
    status_lbl.set_visible(false);

    // 1. Profile header card (avatar + user details)
    let profile_card = GtkBox::new(Orientation::Horizontal, 14);
    profile_card.add_css_class("settings-group");
    profile_card.set_margin_bottom(0);
    let prof_inner = GtkBox::new(Orientation::Horizontal, 14);
    prof_inner.set_margin_top(16);
    prof_inner.set_margin_bottom(16);
    prof_inner.set_margin_start(18);
    prof_inner.set_margin_end(18);
    prof_inner.set_hexpand(true);

    let initial = cur_user
        .chars()
        .next()
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "U".to_string());
    let avatar = Label::new(Some(&initial));
    avatar.add_css_class("user-avatar");
    avatar.set_halign(Align::Center);
    avatar.set_valign(Align::Center);

    let prof_txt = GtkBox::new(Orientation::Vertical, 3);
    prof_txt.set_hexpand(true);
    prof_txt.set_valign(Align::Center);
    let prof_name = Label::new(Some(&cur_user));
    prof_name.add_css_class("row-title");
    prof_name.set_halign(Align::Start);
    let sub_text = match cur_info {
        Some((_, uid, home, _)) => format!("UID {uid}  •  {home}"),
        None => "Active session".to_string(),
    };
    let prof_sub = Label::new(Some(&sub_text));
    prof_sub.add_css_class("row-sub");
    prof_sub.set_halign(Align::Start);
    prof_txt.append(&prof_name);
    prof_txt.append(&prof_sub);

    let you_badge = Label::new(Some("Current User"));
    you_badge.add_css_class("user-badge");
    you_badge.set_valign(Align::Center);

    prof_inner.append(&avatar);
    prof_inner.append(&prof_txt);
    prof_inner.append(&you_badge);
    profile_card.append(&prof_inner);
    page.append(&profile_card);

    // 2. Change Password card (clean grouped rows)
    let pw_group = GtkBox::new(Orientation::Vertical, 0);
    pw_group.add_css_class("settings-group");

    let (pw1_row, _) = make_setting_row("New Password", "Password for your current account");
    let new_pw = Entry::new();
    new_pw.set_placeholder_text(Some("Enter new password"));
    new_pw.set_visibility(false);
    new_pw.set_size_request(240, -1);
    new_pw.set_valign(Align::Center);
    new_pw.add_css_class("glass-entry");
    pw1_row.append(&new_pw);
    pw_group.append(&pw1_row);
    pw_group.append(&make_row_sep());

    let (pw2_row, _) = make_setting_row("Confirm Password", "Re-enter to confirm");
    let confirm_pw = Entry::new();
    confirm_pw.set_placeholder_text(Some("Confirm new password"));
    confirm_pw.set_visibility(false);
    confirm_pw.set_size_request(240, -1);
    confirm_pw.set_valign(Align::Center);
    confirm_pw.add_css_class("glass-entry");
    pw2_row.append(&confirm_pw);
    pw_group.append(&pw2_row);
    pw_group.append(&make_row_sep());

    let (pw_act_row, _) = make_setting_row("Update Password", "Apply immediately via chpasswd");
    let pw_btn = Button::with_label("Update Password");
    pw_btn.add_css_class("pill-btn");
    pw_btn.set_valign(Align::Center);
    pw_act_row.append(&pw_btn);
    pw_group.append(&pw_act_row);
    page.append(&pw_group);

    {
        let np = new_pw.clone();
        let cp = confirm_pw.clone();
        let st = status_lbl.clone();
        let cu = cur_user.clone();
        pw_btn.connect_clicked(move |_| {
            let p1 = np.text().to_string();
            let p2 = cp.text().to_string();
            st.set_visible(true);
            if p1.is_empty() {
                st.set_text("Password cannot be empty");
                return;
            }
            if p1 != p2 {
                st.set_text("Passwords do not match");
                return;
            }
            match set_user_password(&cu, &p1) {
                Ok(()) => {
                    np.set_text("");
                    cp.set_text("");
                    st.set_text(&format!("Password updated for '{cu}'"));
                }
                Err(e) => st.set_text(&format!("Error: {e}")),
            }
        });
    }

    // 3. Other Accounts + collapsible Add User form (single unified card)
    let accounts_card = GtkBox::new(Orientation::Vertical, 0);
    accounts_card.add_css_class("settings-group");

    let (hdr_row, _) = make_setting_row("Other Accounts", "Manage additional local users");
    let toggle_add_btn = Button::with_label("+ Add User");
    toggle_add_btn.add_css_class("pill-btn");
    toggle_add_btn.set_valign(Align::Center);
    hdr_row.append(&toggle_add_btn);
    accounts_card.append(&hdr_row);
    accounts_card.append(&make_row_sep());

    let list_box = GtkBox::new(Orientation::Vertical, 0);
    populate_users_list(&list_box, &cur_user, &status_lbl);
    accounts_card.append(&list_box);

    let add_form = GtkBox::new(Orientation::Vertical, 0);
    add_form.set_visible(false);
    add_form.append(&make_row_sep());

    let (u_row, _) = make_setting_row("Username", "Lowercase letters, digits, '_' or '-'");
    let uname_entry = Entry::new();
    uname_entry.set_placeholder_text(Some("e.g. alex"));
    uname_entry.set_size_request(240, -1);
    uname_entry.set_valign(Align::Center);
    uname_entry.add_css_class("glass-entry");
    u_row.append(&uname_entry);
    add_form.append(&u_row);
    add_form.append(&make_row_sep());

    let (up_row, _) = make_setting_row("Password", "Initial login password");
    let upw_entry = Entry::new();
    upw_entry.set_placeholder_text(Some("Enter password"));
    upw_entry.set_visibility(false);
    upw_entry.set_size_request(240, -1);
    upw_entry.set_valign(Align::Center);
    upw_entry.add_css_class("glass-entry");
    up_row.append(&upw_entry);
    add_form.append(&up_row);
    add_form.append(&make_row_sep());

    let (role_row, _) = make_setting_row("Account Type", "Admin accounts join the wheel group");
    let is_admin = Rc::new(std::cell::Cell::new(false));
    let role_track = GtkBox::new(Orientation::Horizontal, 2);
    role_track.add_css_class("seg-track");
    role_track.set_valign(Align::Center);
    let std_btn = Button::with_label("Standard");
    std_btn.add_css_class("seg-btn");
    std_btn.add_css_class("active");
    let adm_btn = Button::with_label("Admin");
    adm_btn.add_css_class("seg-btn");
    {
        let ia = Rc::clone(&is_admin);
        let sb = std_btn.clone();
        let ab = adm_btn.clone();
        std_btn.connect_clicked(move |_| {
            ia.set(false);
            sb.add_css_class("active");
            ab.remove_css_class("active");
        });
    }
    {
        let ia = Rc::clone(&is_admin);
        let sb = std_btn.clone();
        let ab = adm_btn.clone();
        adm_btn.connect_clicked(move |_| {
            ia.set(true);
            ab.add_css_class("active");
            sb.remove_css_class("active");
        });
    }
    role_track.append(&std_btn);
    role_track.append(&adm_btn);
    role_row.append(&role_track);
    add_form.append(&role_row);
    add_form.append(&make_row_sep());

    let (add_act_row, _) = make_setting_row("Create Account", "Sets up home directory and login");
    let act_btns = GtkBox::new(Orientation::Horizontal, 8);
    act_btns.set_valign(Align::Center);
    let cancel_btn = Button::with_label("Cancel");
    cancel_btn.add_css_class("pill-btn");
    let add_btn = Button::with_label("Create User");
    add_btn.add_css_class("pill-btn");
    act_btns.append(&cancel_btn);
    act_btns.append(&add_btn);
    add_act_row.append(&act_btns);
    add_form.append(&add_act_row);

    accounts_card.append(&add_form);
    page.append(&accounts_card);

    {
        let af = add_form.clone();
        let tb = toggle_add_btn.clone();
        toggle_add_btn.connect_clicked(move |_| {
            let show = !af.is_visible();
            af.set_visible(show);
            tb.set_label(if show { "Close" } else { "+ Add User" });
        });
    }
    {
        let af = add_form.clone();
        let tb = toggle_add_btn.clone();
        cancel_btn.connect_clicked(move |_| {
            af.set_visible(false);
            tb.set_label("+ Add User");
        });
    }

    {
        let ue = uname_entry.clone();
        let pe = upw_entry.clone();
        let ia = Rc::clone(&is_admin);
        let st = status_lbl.clone();
        let lb = list_box.clone();
        let cu = cur_user.clone();
        let af = add_form.clone();
        let tb = toggle_add_btn.clone();
        add_btn.connect_clicked(move |_| {
            let uname = ue.text().trim().to_string();
            let pw = pe.text().to_string();
            st.set_visible(true);
            if !is_valid_username(&uname) {
                st.set_text("Invalid username (lowercase letters, digits, '_' or '-')");
                return;
            }
            if pw.is_empty() {
                st.set_text("Password cannot be empty");
                return;
            }
            let mut args = vec!["useradd", "-m", "-s", "/bin/bash"];
            if ia.get() {
                args.push("-G");
                args.push("wheel");
            }
            args.push(&uname);
            let res = Command::new("doas").args(&args).output();
            match res {
                Ok(o) if o.status.success() => match set_user_password(&uname, &pw) {
                    Ok(()) => {
                        ue.set_text("");
                        pe.set_text("");
                        af.set_visible(false);
                        tb.set_label("+ Add User");
                        st.set_text(&format!("Added user '{uname}'"));
                        populate_users_list(&lb, &cu, &st);
                    }
                    Err(e) => {
                        st.set_text(&format!("User created, but password failed: {e}"));
                        populate_users_list(&lb, &cu, &st);
                    }
                },
                Ok(o) => {
                    let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                    st.set_text(&format!("Could not add user: {err}"));
                }
                Err(e) => st.set_text(&format!("Could not add user: {e}")),
            }
        });
    }

    page.append(&status_lbl);
    page
}

fn build_power_page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 16);
    page.add_css_class("content-pane");
    page.set_valign(Align::Start);

    let (d0, l0, s0) = read_idle_conf();
    let state = Rc::new(RefCell::new((d0, l0, s0)));

    // Screen & Sleep group (slick-idle)
    let idle_group = GtkBox::new(Orientation::Vertical, 0);
    idle_group.add_css_class("settings-group");

    let (dpms_row, _) = make_setting_row("Turn Off Screen", "Dim and power off display when idle");
    {
        let st = Rc::clone(&state);
        let dd = make_idle_dropdown(&[0, 60, 120, 300, 600, 900, 1800], d0, move |secs| {
            let mut cur = st.borrow_mut();
            cur.0 = secs;
            write_idle_conf(cur.0, cur.1, cur.2);
        });
        dpms_row.append(&dd);
    }
    idle_group.append(&dpms_row);
    idle_group.append(&make_row_sep());

    let (lock_row, _) = make_setting_row("Lock Screen", "Automatically lock session after inactivity");
    {
        let st = Rc::clone(&state);
        let dd = make_idle_dropdown(&[0, 60, 120, 300, 600, 900, 1800, 3600], l0, move |secs| {
            let mut cur = st.borrow_mut();
            cur.1 = secs;
            write_idle_conf(cur.0, cur.1, cur.2);
        });
        lock_row.append(&dd);
    }
    idle_group.append(&lock_row);
    idle_group.append(&make_row_sep());

    let (susp_row, _) = make_setting_row("Automatic Sleep", "Suspend system when idle");
    {
        let st = Rc::clone(&state);
        let dd = make_idle_dropdown(&[0, 300, 600, 900, 1800, 3600, 7200], s0, move |secs| {
            let mut cur = st.borrow_mut();
            cur.2 = secs;
            write_idle_conf(cur.0, cur.1, cur.2);
        });
        susp_row.append(&dd);
    }
    idle_group.append(&susp_row);

    page.append(&idle_group);

    // Session Power group
    let pwr_group = GtkBox::new(Orientation::Vertical, 0);
    pwr_group.add_css_class("settings-group");
    let (pwr_row, _) = make_setting_row("Session Power", "Restart or shut down SlickOS");
    let btns = GtkBox::new(Orientation::Horizontal, 8);
    btns.set_valign(Align::Center);
    let reboot_btn = Button::with_label("Restart");
    reboot_btn.add_css_class("pill-btn");
    let poweroff_btn = Button::with_label("Shut Down");
    poweroff_btn.add_css_class("danger-pill-btn");
    reboot_btn.connect_clicked(|_| {
        let _ = Command::new("doas").arg("/sbin/reboot").spawn();
    });
    poweroff_btn.connect_clicked(|_| {
        let _ = Command::new("doas").arg("/sbin/poweroff").spawn();
    });
    btns.append(&reboot_btn);
    btns.append(&poweroff_btn);
    pwr_row.append(&btns);
    pwr_group.append(&pwr_row);
    page.append(&pwr_group);

    page
}

fn build_ui(app: &Application) {
    let provider = Rc::new(CssProvider::new());
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            provider.as_ref(),
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    let active_theme = current_theme();
    apply_theme(&active_theme, &provider);

    let (mon_w, mon_h) = gtk4::gdk::Display::default()
        .and_then(|d| d.monitors().item(0))
        .and_then(|o| o.downcast::<gtk4::gdk::Monitor>().ok())
        .map(|m| {
            let g = m.geometry();
            (g.width().max(800), g.height().max(600))
        })
        .unwrap_or((1280, 720));

    let win = ApplicationWindow::builder()
        .application(app)
        .title("Settings")
        .default_width((mon_w * 58 / 100).clamp(600, 1020))
        .default_height((mon_h * 64 / 100).clamp(440, 740))
        .resizable(true)
        .build();
    win.set_size_request(600, 400);
    win.add_css_class("settings-win");

    let shell = GtkBox::new(Orientation::Horizontal, 0);

    // Left sidebar
    let sidebar = GtkBox::new(Orientation::Vertical, 4);
    sidebar.add_css_class("sidebar");

    let side_hdr = CenterBox::new();
    side_hdr.add_css_class("side-hdr");
    let search_toggle = Button::new();
    search_toggle.set_child(Some(&image_from_png(ICON_SEARCH, 15)));
    search_toggle.add_css_class("hdr-icon-btn");
    let side_title = Label::new(Some("Settings"));
    side_title.add_css_class("side-hdr-title");
    let menu_btn = Button::new();
    menu_btn.set_child(Some(&image_from_png(ICON_MENU, 15)));
    menu_btn.add_css_class("hdr-icon-btn");
    side_hdr.set_start_widget(Some(&search_toggle));
    side_hdr.set_center_widget(Some(&side_title));
    side_hdr.set_end_widget(Some(&menu_btn));
    sidebar.append(&side_hdr);

    let search_entry = Entry::new();
    search_entry.set_placeholder_text(Some("Search settings..."));
    search_entry.add_css_class("search-entry");
    search_entry.set_visible(false);
    sidebar.append(&search_entry);

    {
        let se = search_entry.clone();
        search_toggle.connect_clicked(move |_| {
            let vis = !gtk4::prelude::WidgetExt::is_visible(&se);
            se.set_visible(vis);
            if vis {
                se.grab_focus();
            } else {
                se.set_text("");
            }
        });
    }

    let nav_network = make_nav_button("network-wireless-symbolic", "Network");
    let nav_bluetooth = make_nav_button("bluetooth-active-symbolic", "Bluetooth");
    let nav_sound = make_nav_button("audio-volume-high-symbolic", "Sound");
    let nav_display = make_nav_button("video-display-symbolic", "Display");
    let nav_keyboard = make_nav_button("input-keyboard-symbolic", "Keyboard");
    let nav_mouse = make_nav_button("input-mouse-symbolic", "Mouse");
    let nav_touchpad = make_nav_button("input-touchpad-symbolic", "Touchpad");
    let nav_users = make_nav_button("system-users-symbolic", "Users");
    let nav_datetime = make_nav_button("preferences-system-time-symbolic", "Date & Time");
    let nav_power = make_nav_button("system-shutdown-symbolic", "Power");
    let nav_appearance = make_nav_button("preferences-desktop-appearance-symbolic", "Appearance");
    let nav_about = make_nav_button("dialog-information-symbolic", "About PC");
    nav_appearance.add_css_class("active");

    for b in [
        &nav_network,
        &nav_bluetooth,
        &nav_sound,
        &nav_display,
        &nav_keyboard,
        &nav_mouse,
        &nav_touchpad,
        &nav_users,
        &nav_datetime,
        &nav_power,
        &nav_appearance,
        &nav_about,
    ] {
        sidebar.append(b);
    }

    // Right pane
    let right_pane = GtkBox::new(Orientation::Vertical, 0);
    right_pane.add_css_class("right-pane");
    right_pane.set_hexpand(true);
    right_pane.set_vexpand(true);

    let right_hdr = CenterBox::new();
    right_hdr.add_css_class("right-hdr");
    let back_hdr_btn = Button::new();
    back_hdr_btn.set_child(Some(&image_from_png(ICON_BACK, 16)));
    back_hdr_btn.add_css_class("hdr-icon-btn");
    let right_hdr_title = Label::new(Some("Appearance"));
    right_hdr_title.add_css_class("right-hdr-title");
    right_hdr.set_start_widget(Some(&back_hdr_btn));
    right_hdr.set_center_widget(Some(&right_hdr_title));
    right_pane.append(&right_hdr);

    let stack = Stack::new();
    stack.set_transition_type(StackTransitionType::Crossfade);
    stack.set_transition_duration(150);
    stack.set_vexpand(true);
    stack.set_hexpand(true);

    // Network page (Ethernet and Wi-Fi via iwd)
    let net_page = GtkBox::new(Orientation::Vertical, 12);
    net_page.add_css_class("content-pane");

    let wifi_card = GtkBox::new(Orientation::Vertical, 10);
    wifi_card.add_css_class("field-card");

    let wifi_top = GtkBox::new(Orientation::Horizontal, 10);
    wifi_top.set_valign(Align::Center);
    let wifi_txt = GtkBox::new(Orientation::Vertical, 2);
    wifi_txt.set_hexpand(true);
    let wk = Label::new(Some("Wi-Fi"));
    wk.add_css_class("section-title");
    wk.set_halign(Align::Start);
    let wstatus = Label::new(Some("Scan for nearby wireless networks"));
    wstatus.add_css_class("section-sub");
    wstatus.set_halign(Align::Start);
    wifi_txt.append(&wk);
    wifi_txt.append(&wstatus);
    wifi_top.append(&wifi_txt);

    let wifi_scan_btn = Button::with_label("Scan");
    wifi_scan_btn.add_css_class("pill-btn");
    wifi_top.append(&wifi_scan_btn);
    wifi_card.append(&wifi_top);

    let wifi_list = GtkBox::new(Orientation::Vertical, 6);
    wifi_card.append(&wifi_list);

    let wifi_pw_row = GtkBox::new(Orientation::Horizontal, 8);
    wifi_pw_row.set_visible(false);
    let wifi_pw_entry = Entry::new();
    wifi_pw_entry.set_placeholder_text(Some("Enter Wi-Fi passphrase..."));
    wifi_pw_entry.set_visibility(false);
    wifi_pw_entry.set_hexpand(true);
    wifi_pw_entry.add_css_class("search-entry");
    let wifi_pw_go = Button::with_label("Connect");
    wifi_pw_go.add_css_class("pill-btn");
    wifi_pw_row.append(&wifi_pw_entry);
    wifi_pw_row.append(&wifi_pw_go);
    wifi_card.append(&wifi_pw_row);
    net_page.append(&wifi_card);

    let selected_ssid: Rc<std::cell::RefCell<String>> = Rc::new(std::cell::RefCell::new(String::new()));

    let refresh_wifi = {
        let wl = wifi_list.clone();
        let ws = wstatus.clone();
        let pwr = wifi_pw_row.clone();
        let pwe = wifi_pw_entry.clone();
        let sel_ssid = Rc::clone(&selected_ssid);
        move || {
            while let Some(c) = wl.first_child() {
                wl.remove(&c);
            }
            let dev = fs::read_dir("/sys/class/net")
                .ok()
                .and_then(|rd| {
                    rd.flatten()
                        .find(|e| e.path().join("wireless").exists())
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                });
            let Some(iface) = dev else {
                ws.set_text("No Wi-Fi adapter detected");
                return;
            };
            ws.set_text(&format!("Adapter: {iface}"));
            let _ = Command::new("iwctl").args(["station", &iface, "scan"]).status();
            let Ok(out) = Command::new("iwctl")
                .args(["station", &iface, "get-networks"])
                .output()
            else {
                ws.set_text("iwd not running");
                return;
            };
            let raw = String::from_utf8_lossy(&out.stdout);
            for line in raw.lines().skip(4) {
                let clean: String = line
                    .replace("\x1b[0m", "")
                    .replace("\x1b[1;90m", "")
                    .replace("\x1b[1;32m", "");
                let trimmed = clean.trim();
                if trimmed.is_empty() || trimmed.starts_with('-') {
                    continue;
                }
                let connected = trimmed.starts_with('>');
                let body = trimmed.trim_start_matches('>').trim();
                let parts: Vec<&str> = body.split_whitespace().collect();
                if parts.len() < 2 {
                    continue;
                }
                let ssid = parts[..parts.len() - 2].join(" ");
                let ssid = if ssid.is_empty() {
                    parts[0].to_string()
                } else {
                    ssid
                };
                let sec = parts
                    .get(parts.len().saturating_sub(2))
                    .copied()
                    .unwrap_or("")
                    .to_string();

                let row = GtkBox::new(Orientation::Horizontal, 8);
                let lbl = Label::new(Some(&format!(
                    "{}  ({})",
                    ssid,
                    if connected { "Connected" } else { &sec }
                )));
                lbl.add_css_class("field-value");
                lbl.set_hexpand(true);
                lbl.set_halign(Align::Start);
                row.append(&lbl);

                let btn = Button::with_label(if connected { "Disconnect" } else { "Connect" });
                btn.add_css_class("pill-btn");
                let iface_c = iface.clone();
                let ssid_c = ssid.clone();
                let pwr_c = pwr.clone();
                let pwe_c = pwe.clone();
                let sel_c = Rc::clone(&sel_ssid);
                let ws_c = ws.clone();
                btn.connect_clicked(move |_| {
                    if connected {
                        let _ = Command::new("iwctl")
                            .args(["station", &iface_c, "disconnect"])
                            .spawn();
                        ws_c.set_text(&format!("Disconnected from {ssid_c}"));
                    } else if sec == "open" {
                        let _ = Command::new("iwctl")
                            .args(["station", &iface_c, "connect", &ssid_c])
                            .spawn();
                        ws_c.set_text(&format!("Connecting to {ssid_c}..."));
                    } else {
                        *sel_c.borrow_mut() = format!("{iface_c}\n{ssid_c}");
                        pwe_c.set_text("");
                        pwr_c.set_visible(true);
                        pwe_c.grab_focus();
                    }
                });
                row.append(&btn);
                wl.append(&row);
            }
        }
    };

    {
        let rw = refresh_wifi.clone();
        wifi_scan_btn.connect_clicked(move |_| rw());
    }
    {
        let sel_c = Rc::clone(&selected_ssid);
        let pwe_c = wifi_pw_entry.clone();
        let pwr_c = wifi_pw_row.clone();
        let ws_c = wstatus.clone();
        wifi_pw_go.connect_clicked(move |_| {
            let info = sel_c.borrow().clone();
            let mut it = info.lines();
            if let (Some(iface), Some(ssid)) = (it.next(), it.next()) {
                let pw = pwe_c.text().to_string();
                let _ = Command::new("iwctl")
                    .args(["--passphrase", &pw, "station", iface, "connect", ssid])
                    .spawn();
                ws_c.set_text(&format!("Connecting to {ssid}..."));
                pwr_c.set_visible(false);
            }
        });
    }

    if let Ok(entries) = fs::read_dir("/sys/class/net") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == "lo" {
                continue;
            }
            let state = fs::read_to_string(entry.path().join("operstate"))
                .unwrap_or_else(|_| "unknown".into())
                .trim()
                .to_string();
            let mac = fs::read_to_string(entry.path().join("address"))
                .unwrap_or_default()
                .trim()
                .to_string();
            net_page.append(&make_field_card(
                &format!("Interface ({name})"),
                &format!("{state} • {mac}"),
            ));
        }
    }
    stack.add_named(&wrap_scroll(&net_page), Some("network"));

    // Bluetooth page (bluez / bluetoothctl)
    let bt_page = GtkBox::new(Orientation::Vertical, 12);
    bt_page.add_css_class("content-pane");

    let bt_card = GtkBox::new(Orientation::Vertical, 10);
    bt_card.add_css_class("field-card");

    let bt_top = GtkBox::new(Orientation::Horizontal, 10);
    bt_top.set_valign(Align::Center);
    let bt_txt = GtkBox::new(Orientation::Vertical, 2);
    bt_txt.set_hexpand(true);
    let bk = Label::new(Some("Bluetooth"));
    bk.add_css_class("section-title");
    bk.set_halign(Align::Start);
    let bt_status = Label::new(Some("Manage Bluetooth adapters and audio/input devices"));
    bt_status.add_css_class("section-sub");
    bt_status.set_halign(Align::Start);
    bt_txt.append(&bk);
    bt_txt.append(&bt_status);
    bt_top.append(&bt_txt);

    let bt_pwr_btn = Button::with_label("Power On");
    bt_pwr_btn.add_css_class("pill-btn");
    let bt_scan_btn = Button::with_label("Scan");
    bt_scan_btn.add_css_class("pill-btn");
    bt_top.append(&bt_pwr_btn);
    bt_top.append(&bt_scan_btn);
    bt_card.append(&bt_top);

    let bt_list = GtkBox::new(Orientation::Vertical, 6);
    bt_card.append(&bt_list);
    bt_page.append(&bt_card);

    {
        let bs = bt_status.clone();
        bt_pwr_btn.connect_clicked(move |_| {
            let _ = Command::new("bluetoothctl").args(["power", "on"]).spawn();
            bs.set_text("Bluetooth powered on");
        });
    }
    {
        let bl = bt_list.clone();
        let bs = bt_status.clone();
        bt_scan_btn.connect_clicked(move |_| {
            while let Some(c) = bl.first_child() {
                bl.remove(&c);
            }
            let _ = Command::new("bluetoothctl")
                .args(["--timeout", "4", "scan", "on"])
                .status();
            let Ok(out) = Command::new("bluetoothctl").arg("devices").output() else {
                bs.set_text("bluez not running");
                return;
            };
            let raw = String::from_utf8_lossy(&out.stdout);
            let mut count = 0;
            for line in raw.lines() {
                let parts: Vec<&str> = line.splitn(3, ' ').collect();
                if parts.len() == 3 && parts[0] == "Device" {
                    count += 1;
                    let mac = parts[1].to_string();
                    let name = parts[2].to_string();
                    let row = GtkBox::new(Orientation::Horizontal, 8);
                    let lbl = Label::new(Some(&format!("{name} ({mac})")));
                    lbl.add_css_class("field-value");
                    lbl.set_hexpand(true);
                    lbl.set_halign(Align::Start);
                    let conn_btn = Button::with_label("Connect");
                    conn_btn.add_css_class("pill-btn");
                    let mac_c = mac.clone();
                    let bs_c = bs.clone();
                    conn_btn.connect_clicked(move |_| {
                        let _ = Command::new("bluetoothctl").args(["pair", &mac_c]).status();
                        let _ = Command::new("bluetoothctl").args(["trust", &mac_c]).status();
                        let _ = Command::new("bluetoothctl").args(["connect", &mac_c]).spawn();
                        bs_c.set_text(&format!("Connecting to {mac_c}..."));
                    });
                    row.append(&lbl);
                    row.append(&conn_btn);
                    bl.append(&row);
                }
            }
            bs.set_text(&format!("Found {count} device(s)"));
        });
    }
    stack.add_named(&wrap_scroll(&bt_page), Some("bluetooth"));

    // Sound page
    let sound_page = GtkBox::new(Orientation::Vertical, 12);
    sound_page.add_css_class("content-pane");
    let (init_vol, init_muted) = get_volume_pct();

    let vol_card = GtkBox::new(Orientation::Vertical, 10);
    vol_card.add_css_class("field-card");
    let vol_hdr = GtkBox::new(Orientation::Horizontal, 8);
    let vol_k = Label::new(Some("Output Volume"));
    vol_k.add_css_class("field-label");
    vol_k.set_halign(Align::Start);
    vol_k.set_hexpand(true);
    let vol_v = Label::new(Some(&format!("{init_vol:.0}%")));
    vol_v.add_css_class("field-value");
    vol_hdr.append(&vol_k);
    vol_hdr.append(&vol_v);
    vol_card.append(&vol_hdr);

    let vol_scale = Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 2.0);
    vol_scale.add_css_class("slick-scale");
    vol_scale.set_value(init_vol);
    vol_scale.set_hexpand(true);
    vol_card.append(&vol_scale);
    sound_page.append(&vol_card);

    let snd_actions = GtkBox::new(Orientation::Horizontal, 10);
    let mute_btn = Button::with_label(if init_muted { "Unmute" } else { "Mute" });
    mute_btn.add_css_class("pill-btn");
    let test_btn = Button::with_label("Test Sound");
    test_btn.add_css_class("pill-btn");
    snd_actions.append(&mute_btn);
    snd_actions.append(&test_btn);
    sound_page.append(&snd_actions);

    {
        let v_c = vol_v.clone();
        vol_scale.connect_value_changed(move |s| {
            let val = s.value().round();
            v_c.set_text(&format!("{val:.0}%"));
            let _ = Command::new("wpctl")
                .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{:.2}", val / 100.0)])
                .spawn();
        });
    }
    mute_btn.connect_clicked(|b| {
        let _ = Command::new("wpctl")
            .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
            .status();
        let (_, muted) = get_volume_pct();
        b.set_label(if muted { "Unmute" } else { "Mute" });
    });
    test_btn.connect_clicked(|_| {
        let _ = Command::new("speaker-test")
            .args(["-t", "sine", "-f", "440", "-c", "2", "-l", "1"])
            .spawn();
    });
    stack.add_named(&wrap_scroll(&sound_page), Some("sound"));

    // Display page
    let display_page = build_display_page();
    stack.add_named(&wrap_scroll(&display_page), Some("display"));

    // Keyboard page
    let keyboard_page = build_keyboard_page();
    stack.add_named(&wrap_scroll(&keyboard_page), Some("keyboard"));

    // Mouse page
    let mouse_page = build_mouse_page();
    stack.add_named(&wrap_scroll(&mouse_page), Some("mouse"));

    // Touchpad page
    let touchpad_page = build_touchpad_page();
    stack.add_named(&wrap_scroll(&touchpad_page), Some("touchpad"));

    // Users page
    let users_page = build_users_page();
    stack.add_named(&wrap_scroll(&users_page), Some("users"));

    // Date & Time page
    let datetime_page = build_datetime_page();
    stack.add_named(&wrap_scroll(&datetime_page), Some("datetime"));

    // Power page
    let power_page = build_power_page();
    stack.add_named(&wrap_scroll(&power_page), Some("power"));

    // Appearance page
    let app_page = GtkBox::new(Orientation::Vertical, 16);
    app_page.add_css_class("content-pane");

    // Style (Light / Dark) card
    let style_card = GtkBox::new(Orientation::Vertical, 12);
    style_card.add_css_class("field-card");

    let style_hdr = GtkBox::new(Orientation::Vertical, 2);
    let style_k = Label::new(Some("Style"));
    style_k.add_css_class("section-title");
    style_k.set_halign(Align::Start);
    let style_v = Label::new(Some("Choose Light or Dark appearance for apps and shell"));
    style_v.add_css_class("section-sub");
    style_v.set_halign(Align::Start);
    style_hdr.append(&style_k);
    style_hdr.append(&style_v);
    style_card.append(&style_hdr);

    let theme_row = FlowBox::new();
    theme_row.set_selection_mode(SelectionMode::None);
    theme_row.set_row_spacing(12);
    theme_row.set_column_spacing(14);
    theme_row.set_min_children_per_line(2);
    theme_row.set_max_children_per_line(5);
    theme_row.set_halign(Align::Start);

    let themes = slick_theme::list_available_themes();
    let theme_btns: Rc<RefCell<Vec<(String, Button)>>> = Rc::new(RefCell::new(Vec::new()));
    for tname in &themes {
        let mut chars = tname.chars();
        let label = match chars.next() {
            Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
            None => tname.clone(),
        };
        let btn = make_theme_card(&label, !slick_theme::is_light(tname));
        if tname == &active_theme {
            btn.add_css_class("selected");
        }
        theme_row.insert(&btn, -1);
        theme_btns.borrow_mut().push((tname.clone(), btn));
    }

    for (tname, btn) in theme_btns.borrow().iter() {
        let prov = Rc::clone(&provider);
        let all = Rc::clone(&theme_btns);
        let target = tname.clone();
        btn.connect_clicked(move |_| {
            apply_theme(&target, &prov);
            for (n, b) in all.borrow().iter() {
                if n == &target {
                    b.add_css_class("selected");
                } else {
                    b.remove_css_class("selected");
                }
            }
        });
    }

    style_card.append(&theme_row);
    let custom_hint = Label::new(Some("Custom themes: ~/.config/slickos/themes/*.css"));
    custom_hint.add_css_class("card-sub");
    custom_hint.set_halign(Align::Start);
    style_card.append(&custom_hint);
    app_page.append(&style_card);

    let active_wp = read_wallpaper();
    let presets = [
        (
            "Default",
            "/usr/share/slickos/wallpaper.png",
            "/usr/share/slickos/wallpapers/thumbs/default.png",
        ),
        (
            "Aurora",
            "/usr/share/slickos/wallpapers/aurora.png",
            "/usr/share/slickos/wallpapers/thumbs/aurora.png",
        ),
        (
            "Sunset",
            "/usr/share/slickos/wallpapers/sunset.png",
            "/usr/share/slickos/wallpapers/thumbs/sunset.png",
        ),
        (
            "Graphite",
            "/usr/share/slickos/wallpapers/graphite.png",
            "/usr/share/slickos/wallpapers/thumbs/graphite.png",
        ),
        (
            "Alpine",
            "/usr/share/slickos/wallpapers/alpine.png",
            "/usr/share/slickos/wallpapers/thumbs/alpine.png",
        ),
    ];

    let wp_name_for = |path: &str| -> String {
        for (label, p, _) in presets {
            if p == path {
                return label.to_string();
            }
        }
        std::path::Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Custom")
            .to_string()
    };

    // Wallpaper card with 16:9 thumbnail grid
    let wp_card = GtkBox::new(Orientation::Vertical, 14);
    wp_card.add_css_class("field-card");

    let wp_top = GtkBox::new(Orientation::Horizontal, 12);
    wp_top.set_valign(Align::Center);
    let wp_top_txt = GtkBox::new(Orientation::Vertical, 2);
    wp_top_txt.set_hexpand(true);
    let h_k = Label::new(Some("Wallpaper"));
    h_k.add_css_class("section-title");
    h_k.set_halign(Align::Start);
    let h_sub = Label::new(Some(&format!("Current: {}", wp_name_for(&active_wp))));
    h_sub.add_css_class("section-sub");
    h_sub.set_halign(Align::Start);
    h_sub.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    wp_top_txt.append(&h_k);
    wp_top_txt.append(&h_sub);
    wp_top.append(&wp_top_txt);

    let choose_btn = Button::with_label("Browse in Files...");
    choose_btn.add_css_class("pill-btn");
    choose_btn.set_valign(Align::Center);
    wp_top.append(&choose_btn);
    wp_card.append(&wp_top);

    let wp_flow = FlowBox::new();
    wp_flow.set_halign(Align::Start);
    wp_flow.set_valign(Align::Start);
    wp_flow.set_hexpand(false);
    wp_flow.set_vexpand(false);
    wp_flow.set_selection_mode(SelectionMode::None);
    wp_flow.set_homogeneous(false);
    wp_flow.set_min_children_per_line(3);
    wp_flow.set_max_children_per_line(5);
    wp_flow.set_row_spacing(10);
    wp_flow.set_column_spacing(10);

    let mut wp_buttons: Vec<(String, String, Button)> = Vec::new();
    for (label, path, thumb) in presets {
        let btn = Button::new();
        btn.add_css_class("wp-tile");
        btn.set_hexpand(false);
        btn.set_vexpand(false);
        btn.set_halign(Align::Start);
        btn.set_valign(Align::Start);
        if active_wp == path {
            btn.add_css_class("selected");
        }
        let col = GtkBox::new(Orientation::Vertical, 5);
        col.set_vexpand(false);
        col.set_valign(Align::Start);
        let frame = GtkBox::new(Orientation::Vertical, 0);
        frame.add_css_class("wp-preview-frame");
        frame.set_size_request(152, 86);
        frame.set_hexpand(false);
        frame.set_vexpand(false);
        frame.set_overflow(gtk4::Overflow::Hidden);
        let preview_path = if std::path::Path::new(thumb).exists() {
            thumb
        } else {
            path
        };
        if let Ok(tex) = gdk::Texture::from_filename(preview_path) {
            let pic = Picture::for_paintable(&tex);
            pic.set_content_fit(ContentFit::Cover);
            pic.set_can_shrink(true);
            pic.set_size_request(152, 86);
            pic.set_hexpand(false);
            pic.set_vexpand(false);
            frame.append(&pic);
        }
        let lbl = Label::new(Some(label));
        lbl.add_css_class("field-value");
        col.append(&frame);
        col.append(&lbl);
        btn.set_child(Some(&col));
        wp_flow.insert(&btn, -1);
        wp_buttons.push((label.to_string(), path.to_string(), btn));
    }
    wp_card.append(&wp_flow);
    app_page.append(&wp_card);

    let all_wp_btns = Rc::new(wp_buttons);
    for (label, path, btn) in all_wp_btns.iter() {
        let l = label.clone();
        let p = path.clone();
        let all_c = Rc::clone(&all_wp_btns);
        let b_c = btn.clone();
        let sub_c = h_sub.clone();
        btn.connect_clicked(move |_| {
            apply_wallpaper(&p);
            sub_c.set_text(&format!("Current: {l}"));
            for (_, _, other) in all_c.iter() {
                other.remove_css_class("selected");
            }
            b_c.add_css_class("selected");
        });
    }

    {
        let all_c = Rc::clone(&all_wp_btns);
        let sub_c = h_sub.clone();
        let choose_c = choose_btn.clone();
        choose_btn.connect_clicked(move |_| {
            choose_c.set_sensitive(false);
            let (tx, rx) = std::sync::mpsc::channel::<Option<String>>();
            std::thread::spawn(move || {
                let picked = Command::new("slick-files")
                    .arg("--pick-image")
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                    .filter(|s| !s.is_empty());
                let _ = tx.send(picked);
            });
            let all_inner = Rc::clone(&all_c);
            let sub_i = sub_c.clone();
            let ch_i = choose_c.clone();
            glib::timeout_add_local(std::time::Duration::from_millis(60), move || {
                match rx.try_recv() {
                    Ok(Some(p_str)) => {
                        ch_i.set_sensitive(true);
                        apply_wallpaper(&p_str);
                        let fname = std::path::Path::new(&p_str)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("Custom")
                            .to_string();
                        sub_i.set_text(&format!("Current: {fname}"));
                        for (_, _, other) in all_inner.iter() {
                            other.remove_css_class("selected");
                        }
                        glib::ControlFlow::Break
                    }
                    Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        ch_i.set_sensitive(true);
                        glib::ControlFlow::Break
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                }
            });
        });
    }

    stack.add_named(&wrap_scroll(&app_page), Some("appearance"));

    // About PC page
    let about_page = GtkBox::new(Orientation::Vertical, 10);
    about_page.add_css_class("content-pane");

    let brand_row = GtkBox::new(Orientation::Horizontal, 12);
    brand_row.set_halign(Align::Center);
    brand_row.set_margin_top(6);
    brand_row.set_margin_bottom(12);
    if let Ok(tex) = gdk::Texture::from_bytes(&glib::Bytes::from_static(LOGO_PNG)) {
        let pic = Picture::for_paintable(&tex);
        pic.set_size_request(52, 52);
        pic.set_can_shrink(true);
        brand_row.append(&pic);
    }
    let brand_lbl = Label::new(Some("SlickOS"));
    brand_lbl.add_css_class("about-brand-title");
    brand_row.append(&brand_lbl);
    about_page.append(&brand_row);

    let hostname = fs::read_to_string("/etc/hostname")
        .unwrap_or_else(|_| "slickos".into())
        .trim()
        .to_string();
    let dev_card = GtkBox::new(Orientation::Vertical, 2);
    dev_card.add_css_class("field-card-focus");
    let dev_k = Label::new(Some("Device Name"));
    dev_k.add_css_class("field-label");
    dev_k.set_halign(Align::Start);
    let dev_entry = Entry::new();
    dev_entry.set_text(&hostname);
    dev_entry.add_css_class("field-entry");
    dev_card.append(&dev_k);
    dev_card.append(&dev_entry);
    about_page.append(&dev_card);

    about_page.append(&make_field_card("Operating System", "SlickOS 1.0"));
    about_page.append(&make_field_card("Hardware Model", &read_hw_model()));
    about_page.append(&make_field_card("Kernel", &format!("Linux {}", read_uname("-r"))));
    about_page.append(&make_field_card("Memory", &read_mem_total()));
    stack.add_named(&wrap_scroll(&about_page), Some("about"));

    // Navigation + Search filtering
    let navs = [
        (nav_network.clone(), "network", "Network"),
        (nav_bluetooth.clone(), "bluetooth", "Bluetooth"),
        (nav_sound.clone(), "sound", "Sound"),
        (nav_display.clone(), "display", "Display"),
        (nav_keyboard.clone(), "keyboard", "Keyboard"),
        (nav_mouse.clone(), "mouse", "Mouse"),
        (nav_touchpad.clone(), "touchpad", "Touchpad"),
        (nav_users.clone(), "users", "Users"),
        (nav_datetime.clone(), "datetime", "Date & Time"),
        (nav_power.clone(), "power", "Power"),
        (nav_appearance.clone(), "appearance", "Appearance"),
        (nav_about.clone(), "about", "About PC"),
    ];
    stack.set_visible_child_name("appearance");

    let all_btns: Vec<Button> = navs.iter().map(|(b, _, _)| b.clone()).collect();
    for (btn, page_id, page_title) in &navs {
        let btns_c = all_btns.clone();
        let stack_c = stack.clone();
        let hdr_c = right_hdr_title.clone();
        let btn_c = btn.clone();
        let pid = *page_id;
        let ptitle = *page_title;
        btn.connect_clicked(move |_| {
            for b in &btns_c {
                b.remove_css_class("active");
            }
            btn_c.add_css_class("active");
            hdr_c.set_text(ptitle);
            stack_c.set_visible_child_name(pid);
        });
    }

    {
        let btns_info: Vec<(Button, &'static str)> =
            navs.iter().map(|(b, _, t)| (b.clone(), *t)).collect();
        search_entry.connect_changed(move |e| {
            let q = e.text().to_lowercase();
            for (b, title) in &btns_info {
                b.set_visible(q.is_empty() || title.to_lowercase().contains(&q));
            }
        });
    }

    {
        let btns_c = all_btns.clone();
        let stack_c = stack.clone();
        let hdr_c = right_hdr_title.clone();
        let first_btn = nav_appearance.clone();
        back_hdr_btn.connect_clicked(move |_| {
            for b in &btns_c {
                b.remove_css_class("active");
            }
            first_btn.add_css_class("active");
            hdr_c.set_text("Appearance");
            stack_c.set_visible_child_name("appearance");
        });
    }

    right_pane.append(&stack);
    shell.append(&sidebar);
    shell.append(&right_pane);
    win.set_child(Some(&shell));
    win.present();
}

fn main() {
    let app = Application::builder()
        .application_id("org.slickos.Settings")
        .build();
    app.connect_activate(build_ui);
    app.run();
}
