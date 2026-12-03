use std::collections::VecDeque;
use std::net::IpAddr;
use std::time::Instant;

use crate::config::{Config, PingColors, TargetEntry, WaveSpeed, WaveStyle};
use crate::ping::{PingResult, PingTier};
use crate::ui::win_util::{lerp_color, rgb, BG_MAIN};

#[derive(Clone, Debug)]
pub struct HistoryCell {
    pub text: String,
    pub tier: PingTier,
    pub prev_text: String,
    pub prev_tier: PingTier,
    pub anim_start: Option<Instant>,
}

pub struct TargetStats {
    pub target: TargetEntry,
    pub loss_window: VecDeque<bool>,
    pub avg_window: VecDeque<u32>,
    pub history: VecDeque<HistoryCell>,
    pub resolved_ip: Option<IpAddr>,
    pub last_ttl: Option<u8>,
    loss_max: usize,
    avg_max: usize,
    history_max: usize,
    effective_interval_ms: u64,
}

impl TargetStats {
    pub fn new(target: TargetEntry, cfg: &Config) -> Self {
        let effective_interval_ms = target.interval_ms.unwrap_or(cfg.refresh_interval_ms);
        let mut history = VecDeque::with_capacity(cfg.history_count);
        for _ in 0..cfg.history_count {
            history.push_back(HistoryCell {
                text: "...".to_string(),
                tier: PingTier::Empty,
                prev_text: "...".to_string(),
                prev_tier: PingTier::Empty,
                anim_start: None,
            });
        }
        Self {
            target,
            loss_window: VecDeque::with_capacity(cfg.loss_window_size),
            avg_window: VecDeque::with_capacity(cfg.avg_window_size),
            history,
            resolved_ip: None,
            last_ttl: None,
            loss_max: cfg.loss_window_size,
            avg_max: cfg.avg_window_size,
            history_max: cfg.history_count,
            effective_interval_ms,
        }
    }

    /// Computes adaptive `(step_ms, dur_ms)` for this row's wave animation.
    /// Auto-disables wave below `80ms` interval and scales smoothly to fit within 80% of interval.
    fn wave_timings(&self, wave_style: WaveStyle, wave_speed: WaveSpeed) -> Option<(u64, u64)> {
        if !wave_style.is_enabled() || self.effective_interval_ms < 300 {
            return None;
        }
        let (cascade_ms, fade_ms) = wave_speed.timing_ms();
        let base_step = if wave_style == WaveStyle::Slide {
            cascade_ms / 2
        } else {
            cascade_ms
        };
        let base_dur = if wave_style == WaveStyle::Pulse {
            (fade_ms * 3 / 2).max(1)
        } else {
            fade_ms.max(1)
        };

        let cols = self.history.len().max(1) as u64;
        let base_total = (cols - 1) * base_step + base_dur;
        let budget = (self.effective_interval_ms * 80) / 100;

        if base_total > budget && base_total > 0 {
            let factor = budget as f32 / base_total as f32;
            let step = ((base_step as f32 * factor).round() as u64).max(1);
            let dur = ((base_dur as f32 * factor).round() as u64).max(16);
            Some((step, dur))
        } else {
            Some((base_step, base_dur))
        }
    }

    pub fn push(&mut self, res: PingResult, wave_style: WaveStyle) -> bool {
        let now = Instant::now();
        if res.resolved_ip.is_some() {
            self.resolved_ip = res.resolved_ip;
        }
        self.last_ttl = res.ttl;

        if self.loss_window.len() == self.loss_max {
            self.loss_window.pop_front();
        }
        self.loss_window.push_back(res.is_lost);

        if let Some(ms) = res.latency_ms {
            if self.avg_window.len() == self.avg_max {
                self.avg_window.pop_front();
            }
            self.avg_window.push_back(ms);
        }

        let old_slots: Vec<(String, PingTier)> = self
            .history
            .iter()
            .map(|c| (c.text.clone(), c.tier))
            .collect();

        if self.history.len() == self.history_max {
            self.history.pop_back();
        }
        self.history.push_front(HistoryCell {
            text: res.display,
            tier: res.tier,
            prev_text: "...".to_string(),
            prev_tier: PingTier::Empty,
            anim_start: None,
        });

        let allow_wave = wave_style.is_enabled() && self.effective_interval_ms >= 300;
        let mut animated = false;
        for (idx, cell) in self.history.iter_mut().enumerate() {
            if let Some((pt, p_tier)) = old_slots.get(idx) {
                cell.prev_text = pt.clone();
                cell.prev_tier = *p_tier;
            }
            if allow_wave && cell.tier != PingTier::Empty {
                cell.anim_start = Some(now);
                animated = true;
            }
        }
        animated
    }

    pub fn reset(&mut self) {
        self.loss_window.clear();
        self.avg_window.clear();
        self.resolved_ip = None;
        self.last_ttl = None;
        for cell in &mut self.history {
            cell.text = "...".to_string();
            cell.tier = PingTier::Empty;
            cell.prev_text = "...".to_string();
            cell.prev_tier = PingTier::Empty;
            cell.anim_start = None;
        }
    }

    pub fn loss_pct(&self) -> f64 {
        if self.loss_window.is_empty() {
            return 0.0;
        }
        let lost = self.loss_window.iter().filter(|&&b| b).count();
        (lost as f64 / self.loss_window.len() as f64) * 100.0
    }

    pub fn avg_ms(&self) -> u32 {
        if self.avg_window.is_empty() {
            return 0;
        }
        let sum: u64 = self.avg_window.iter().map(|&v| v as u64).sum();
        (sum / self.avg_window.len() as u64) as u32
    }

    pub fn tier_color(tier: PingTier, colors: &PingColors) -> u32 {
        match tier {
            PingTier::Empty => rgb(0x44, 0x44, 0x44),
            PingTier::Low => colors.low,
            PingTier::Medium => colors.medium,
            PingTier::High => colors.high,
            PingTier::Timeout => colors.timeout,
        }
    }

    pub fn loss_color(&self, colors: &PingColors) -> u32 {
        let pct = self.loss_pct();
        if pct > 10.0 {
            colors.timeout
        } else if pct > 0.0 {
            colors.high
        } else {
            rgb(0x77, 0x77, 0x77)
        }
    }

    pub fn avg_color(&self, colors: &PingColors) -> u32 {
        let avg = self.avg_ms();
        if avg < 100 {
            colors.low
        } else if avg <= 200 {
            colors.medium
        } else {
            colors.high
        }
    }

    pub fn cell_render_state(
        &self,
        idx: usize,
        wave_style: WaveStyle,
        wave_speed: WaveSpeed,
        colors: &PingColors,
        now: Instant,
    ) -> (&str, u32, f32, f32) {
        let cell = &self.history[idx];
        let target_color = Self::tier_color(cell.tier, colors);
        let Some((step_ms, dur_ms)) = self.wave_timings(wave_style, wave_speed) else {
            return (&cell.text, target_color, 0.0, 0.0);
        };
        let Some(start) = cell.anim_start else {
            return (&cell.text, target_color, 0.0, 0.0);
        };

        let delay = (idx as u64) * step_ms;
        let elapsed = now.saturating_duration_since(start).as_millis() as u64;

        // Keep showing the previous value until the wave reaches this column
        if elapsed < delay {
            let prev_col = Self::tier_color(cell.prev_tier, colors);
            return (&cell.prev_text, prev_col, 0.0, 0.0);
        }

        if elapsed >= delay + dur_ms {
            return (&cell.text, target_color, 0.0, 0.0);
        }

        let t = (elapsed - delay) as f32 / dur_ms as f32;
        let ease = 1.0 - (1.0 - t).powi(3);

        match wave_style {
            WaveStyle::Glow => {
                let peak = match idx {
                    0 => 0.85,
                    1 => 0.60,
                    _ => 0.42,
                };
                let bright = lerp_color(target_color, rgb(0xff, 0xff, 0xff), peak);
                (&cell.text, lerp_color(bright, target_color, ease), 0.0, 0.0)
            }
            WaveStyle::Pulse => {
                let env = if t < 0.22 {
                    t / 0.22
                } else {
                    let d = (t - 0.22) / 0.78;
                    (1.0 - d) * (1.0 - d)
                };
                let (txt_peak, bg_peak) = match idx {
                    0 => (0.95, 1.0),
                    1 => (0.78, 0.75),
                    _ => (0.62, 0.55),
                };
                let text_col = lerp_color(target_color, rgb(0xff, 0xff, 0xff), env * txt_peak);
                (&cell.text, text_col, 0.0, env * bg_peak)
            }
            WaveStyle::Fade => {
                let dim = lerp_color(BG_MAIN, target_color, 0.20);
                (&cell.text, lerp_color(dim, target_color, ease), 0.0, 0.0)
            }
            WaveStyle::Slide => {
                let col = if idx == 0 {
                    let dim = lerp_color(BG_MAIN, target_color, 0.20);
                    lerp_color(dim, target_color, ease)
                } else {
                    target_color
                };
                (&cell.text, col, 1.0 - ease, 0.0)
            }
            WaveStyle::Off => (&cell.text, target_color, 0.0, 0.0),
        }
    }
}

pub struct AppStats {
    pub rows: Vec<TargetStats>,
}

impl AppStats {
    pub fn from_config(cfg: &Config) -> Self {
        let rows = cfg
            .targets
            .iter()
            .map(|t| TargetStats::new(t.clone(), cfg))
            .collect();
        Self { rows }
    }

    pub fn reset(&mut self) {
        for r in &mut self.rows {
            r.reset();
        }
    }

    pub fn has_active_animations(
        &mut self,
        wave_style: WaveStyle,
        wave_speed: WaveSpeed,
        now: Instant,
    ) -> bool {
        if !wave_style.is_enabled() {
            for row in &mut self.rows {
                for cell in &mut row.history {
                    cell.anim_start = None;
                }
            }
            return false;
        }
        let mut active = false;
        for row in &mut self.rows {
            let Some((step, dur_ms)) = row.wave_timings(wave_style, wave_speed) else {
                for cell in &mut row.history {
                    cell.anim_start = None;
                }
                continue;
            };
            for (idx, cell) in row.history.iter_mut().enumerate() {
                if let Some(start) = cell.anim_start {
                    let total = (idx as u64) * step + dur_ms;
                    if now.saturating_duration_since(start).as_millis() as u64 >= total {
                        cell.anim_start = None;
                    } else {
                        active = true;
                    }
                }
            }
        }
        active
    }

    pub fn build_window_title(&self) -> String {
        if self.rows.is_empty() {
            return "NanoPing".to_string();
        }
        let parts: Vec<String> = self
            .rows
            .iter()
            .map(|r| {
                let loss = r.loss_pct().round() as u32;
                let val = if r.avg_window.is_empty() {
                    if r.loss_window.is_empty() {
                        "...".to_string()
                    } else {
                        "T/O".to_string()
                    }
                } else {
                    r.avg_ms().to_string()
                };
                if loss > 0 {
                    format!("{val} (L:{loss})")
                } else {
                    val
                }
            })
            .collect();
        format!("NanoPing \u{00B7} {}", parts.join(" | "))
    }
}