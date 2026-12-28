//! Виртуальное перо для проверок без планшета: подаёт в окно те же события, что Windows Ink
//! даёт от настоящего пера (касание с силой нажима, движение и кнопка указателя). Включается
//! переменной окружения `PAINT_VIRTUAL_PEN`:
//!
//! - `demo` — встроенный набор мазков: нарастание и спад нажима, лёгкий и сильный нажим,
//!   короткие касания, мазок обратным концом пера (ластик);
//! - путь к CSV `t_ms,x,y,pressure,phase[,eraser]` — x, y в точках холста, нажим 0..1,
//!   phase: `down`, `move`, `up`.
//!
//! Нажим идёт в окно через событие касания, как у Windows Ink, — проверяется тот же путь, что
//! на планшете под Windows (`main.rs`, обработка `Touch { force }`).

use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Down,
    Move,
    Up,
    /// Колесо мыши: фаза `wheel:<линий>` — знаковое смещение в `Sample::delta`
    /// (замеры масштабирования на больших холстах, issue #117 / ROADMAP #382).
    Wheel,
    /// Средняя кнопка: `mdown`/`mmove`/`mup` — перетаскивание холста (панорама).
    MDown,
    MMove,
    MUp,
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub t: Duration,
    /// Точка холста.
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
    pub phase: Phase,
    pub eraser: bool,
    /// Смещение колеса (знаковое, в линиях) — только для `Phase::Wheel`.
    pub delta: f32,
}

pub struct VirtualPen {
    samples: Vec<Sample>,
    next: usize,
    started: Option<std::time::Instant>,
    /// Ждать столько кадров перед началом — пока окно и холст разложатся.
    warmup: u32,
}

impl VirtualPen {
    pub fn from_env() -> Option<VirtualPen> {
        let spec = std::env::var("PAINT_VIRTUAL_PEN").ok()?;
        let samples = if spec == "demo" { demo() } else { load_csv(&spec).ok()? };
        Some(VirtualPen { samples, next: 0, started: None, warmup: 30 })
    }

    pub fn finished(&self) -> bool {
        self.next >= self.samples.len()
    }

    pub fn ends_with_navigation(&self) -> bool {
        self.samples.last().is_some_and(|s| matches!(s.phase,
            Phase::Wheel | Phase::MDown | Phase::MMove | Phase::MUp))
    }

    /// Образцы, время которых пришло.
    pub fn due(&mut self) -> Vec<Sample> {
        if self.warmup > 0 {
            self.warmup -= 1;
            return Vec::new();
        }
        let started = *self.started.get_or_insert_with(std::time::Instant::now);
        let now = started.elapsed();
        let mut out = Vec::new();
        while self.next < self.samples.len() && self.samples[self.next].t <= now {
            out.push(self.samples[self.next]);
            self.next += 1;
        }
        out
    }
}

fn load_csv(path: &str) -> Result<Vec<Sample>, Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    for line in std::fs::read_to_string(path)?.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("t_ms") {
            continue;
        }
        let f: Vec<&str> = line.split(',').map(str::trim).collect();
        if f.len() < 5 {
            continue;
        }
        let (phase, pressure, delta) = match f[4] {
            "down" => (Phase::Down, f[3].parse::<f32>()?.clamp(0.0, 1.0), 0.0),
            "up" => (Phase::Up, f[3].parse::<f32>()?.clamp(0.0, 1.0), 0.0),
            "mdown" => (Phase::MDown, 0.0, 0.0),
            "mmove" => (Phase::MMove, 0.0, 0.0),
            "mup" => (Phase::MUp, 0.0, 0.0),
            p if p.starts_with("wheel:") => (Phase::Wheel, 0.0, p["wheel:".len()..].parse()?),
            _ => (Phase::Move, f[3].parse::<f32>()?.clamp(0.0, 1.0), 0.0),
        };
        out.push(Sample {
            t: Duration::from_secs_f64(f[0].parse::<f64>()? / 1000.0),
            x: f[1].parse()?,
            y: f[2].parse()?,
            pressure,
            phase,
            eraser: f.get(5).is_some_and(|v| *v == "1" || *v == "eraser"),
            delta,
        });
    }
    Ok(out)
}

/// Встроенные мазки: что обычно проверяют на живом пере.
fn demo() -> Vec<Sample> {
    let mut out = Vec::new();
    let mut t = 0.0f64;
    let mut stroke = |out: &mut Vec<Sample>, n: usize, f: &dyn Fn(f32) -> (f32, f32, f32), eraser: bool| {
        for i in 0..=n {
            let u = i as f32 / n as f32;
            let (x, y, p) = f(u);
            let phase = if i == 0 {
                Phase::Down
            } else if i == n {
                Phase::Up
            } else {
                Phase::Move
            };
            out.push(Sample { t: Duration::from_secs_f64(t), x, y, pressure: p, phase, eraser, delta: 0.0 });
            t += 0.008; // 125 точек в секунду, как у планшетов
        }
        t += 0.25;
    };
    // 1. Нарастание и спад нажима по волне
    stroke(&mut out, 160, &|u| (60.0 + u * 520.0, 120.0 + (u * 9.0).sin() * 30.0, (u * std::f32::consts::PI).sin()), false);
    // 2. Лёгкий нажим 0,15 и сильный 1,0 — две прямые
    stroke(&mut out, 80, &|u| (60.0 + u * 520.0, 220.0, 0.15), false);
    stroke(&mut out, 80, &|u| (60.0 + u * 520.0, 270.0, 1.0), false);
    // 3. Короткие касания с разным нажимом
    for k in 0..8 {
        let x = 80.0 + k as f32 * 60.0;
        let p = (k + 1) as f32 / 8.0;
        stroke(&mut out, 6, &move |u| (x + u * 3.0, 340.0, p), false);
    }
    // 4. Быстрый штрих с резким нажатием в начале — проверка «кляксы» на старте
    stroke(&mut out, 40, &|u| (60.0 + u * 520.0, 420.0 - u * 40.0, if u < 0.1 { 1.0 } else { 0.4 }), false);
    // 5. Обратный конец пера стирает поперёк первой волны
    stroke(&mut out, 60, &|u| (320.0, 60.0 + u * 140.0, 0.8), true);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #382: CSV понимает колесо (`wheel:<линий>`) и среднюю кнопку (панорама).
    #[test]
    fn csv_parses_wheel_and_middle_phases() {
        let dir = std::env::temp_dir().join(format!("vp-csv-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("s.csv");
        std::fs::write(&path, "t_ms,x,y,pressure,phase\n0,10,20,1,down\n10,30,40,0,wheel:-120\n20,50,60,0,wheel:120\n30,70,80,0,mdown\n40,90,100,0,mmove\n50,110,120,0,mup\n").unwrap();
        let s = load_csv(path.to_str().unwrap()).unwrap();
        assert_eq!(s.len(), 6);
        assert_eq!(s[0].phase, Phase::Down);
        assert_eq!(s[1].phase, Phase::Wheel);
        assert_eq!(s[1].delta, -120.0);
        assert_eq!(s[2].phase, Phase::Wheel);
        assert_eq!(s[2].delta, 120.0);
        assert_eq!(s[3].phase, Phase::MDown);
        assert_eq!(s[4].phase, Phase::MMove);
        assert_eq!(s[5].phase, Phase::MUp);
        let mut vp = VirtualPen { samples: s, next: 6, started: None, warmup: 0 };
        assert!(vp.ends_with_navigation());
        vp.samples.truncate(3);
        assert!(vp.ends_with_navigation());
        vp.samples.last_mut().unwrap().phase = Phase::Up;
        assert!(!vp.ends_with_navigation());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
