use super::{Segment, SegmentData};
use crate::config::{InputData, RateWindow, SegmentId};
use chrono::{DateTime, Datelike, Duration, Local, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const FIVE_HOURS: i64 = 5 * 3600;
const WEEK: i64 = 7 * 86400;
const CACHE_NAME: &str = ".native_usage.json";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Sample {
    #[serde(flatten)]
    window: RateWindow,
    observed_at: i64,
}

impl Sample {
    fn valid(self, now: i64, duration: i64) -> bool {
        self.observed_at > 0
            && self.observed_at <= now
            && (0.0..=100.0).contains(&self.window.used_percentage)
            && self.window.resets_at > self.observed_at
            && self.window.resets_at - self.observed_at <= duration + 60
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Quota {
    five_hour: Option<Sample>,
    seven_day: Option<Sample>,
    cleared_at: i64,
}

impl Quota {
    fn validate(&mut self, now: i64) {
        // 已结束的短窗只证明额度已恢复, 不推算下一次截止时间
        self.five_hour = self.five_hour.filter(|s| s.valid(now, FIVE_HOURS));
        self.seven_day = self
            .seven_day
            .filter(|s| s.valid(now, WEEK) && s.window.resets_at > now);
        if !self
            .seven_day
            .is_some_and(|s| (1..=s.observed_at).contains(&self.cleared_at))
        {
            self.cleared_at = 0;
        }
    }

    fn merge(&mut self, other: Self) {
        self.cleared_at = self.cleared_at.max(other.cleared_at);
        for (slot, incoming) in [
            (&mut self.five_hour, other.five_hour),
            (&mut self.seven_day, other.seven_day),
        ] {
            *slot = slot.filter(|s| s.observed_at >= self.cleared_at);
            let Some(new) = incoming.filter(|s| s.observed_at >= self.cleared_at) else {
                continue;
            };
            if slot.is_none_or(|old| {
                (new.window.resets_at, new.window.used_percentage)
                    > (old.window.resets_at, old.window.used_percentage)
            }) {
                *slot = Some(new);
            }
        }
    }
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
struct Session {
    id: u64,
    five_hour: Option<RateWindow>,
    seven_day: Option<RateWindow>,
    requests: Option<u64>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct PendingZero {
    session: u64,
    five_hour: Option<Sample>,
    at: i64,
    reset: i64,
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Cache {
    quota: Quota,
    sessions: Vec<Session>,
    pending: Option<PendingZero>,
    codexbar_sync: bool,
}

impl Cache {
    fn observe(&mut self, input: &InputData, now: i64, shared: Quota) {
        self.quota.validate(now);
        if self.quota.seven_day.is_none() {
            self.pending = None;
        }
        let sample = |value: Option<RateWindow>, duration| {
            value
                .map(|window| Sample {
                    window,
                    observed_at: now,
                })
                .filter(|s| s.valid(now, duration))
        };
        let mut five = sample(input.rate_limits.five_hour, FIVE_HOURS);
        let paired = five.is_some();
        let mut week = sample(input.rate_limits.seven_day, WEEK);
        if five.is_none() && week.is_none() {
            return;
        }

        // 只记录会话指纹, 重绘和窗口消失都不能延长旧观测的时间
        let mut hash = DefaultHasher::new();
        input
            .session_id
            .as_deref()
            .unwrap_or(&input.transcript_path)
            .hash(&mut hash);
        let id = hash.finish();
        let index = self.sessions.iter().position(|s| s.id == id);
        let mut last = index.map(|i| self.sessions.remove(i)).unwrap_or_default();
        last.id = id;
        let requests = input.prompt_cache.as_ref().and_then(|pc| pc.requests);
        let fresh_request = matches!((requests, last.requests), (Some(n), Some(old)) if n > old);
        last.requests = requests.or(last.requests);
        let previous_week = last.seven_day;
        for (slot, incoming) in [
            (&mut last.five_hour, &mut five),
            (&mut last.seven_day, &mut week),
        ] {
            if let Some(s) = incoming {
                if *slot == Some(s.window) && !fresh_request {
                    *incoming = None;
                } else {
                    *slot = Some(s.window);
                }
            }
        }
        self.sessions.insert(index.unwrap_or(0), last);
        self.sessions.truncate(64);

        // 新见的空闲终端可能只重绘清零前的周用量, 等到该终端实际推进再采用
        if !paired && previous_week.is_none() {
            let mut visible = self.quota;
            visible.merge(shared);
            if let (Some(current), Some(new)) = (visible.seven_day, week) {
                if visible.cleared_at > 0
                    && new.window.resets_at == current.window.resets_at
                    && new.window.used_percentage > current.window.used_percentage + 1.0
                {
                    return;
                }
            }
        }

        // 中枢的清零点只用于接受本机后续响应, 不能把对端数字或时间当作本机采样
        if shared.cleared_at > 0 {
            if five.is_some()
                && self
                    .quota
                    .five_hour
                    .is_some_and(|s| s.observed_at < shared.cleared_at)
            {
                self.quota.five_hour = None;
            }
            if week.is_some()
                && self
                    .quota
                    .seven_day
                    .is_some_and(|s| s.observed_at < shared.cleared_at)
            {
                self.quota.seven_day = None;
                self.pending = None;
            }
        }

        // 同周清零需要同一会话的后续响应确认, 旧终端定时刷新不算第二次确认
        if let (Some(old), Some(new)) = (self.quota.seven_day, week) {
            let reset = new.window.resets_at;
            let used = new.window.used_percentage;
            if reset > old.window.resets_at {
                self.pending = None;
                self.quota.cleared_at = 0;
            } else if reset == old.window.resets_at {
                if let Some(p) = &self.pending {
                    if p.session == id && p.reset == reset {
                        if used >= old.window.used_percentage {
                            self.pending = None;
                        } else if (1..=now).contains(&p.at) && (used > 0.0 || now - p.at >= 120) {
                            self.quota = Quota {
                                five_hour: p.five_hour.filter(|s| s.valid(now, FIVE_HOURS)),
                                cleared_at: p.at,
                                ..Default::default()
                            };
                            self.pending = None;
                        }
                    }
                }
                if used == 0.0
                    && previous_week
                        .is_some_and(|w| w.resets_at == reset && w.used_percentage > 0.0)
                    && self.pending.is_none()
                {
                    self.pending = Some(PendingZero {
                        session: id,
                        five_hour: five.filter(|s| s.window.used_percentage == 0.0),
                        at: now,
                        reset,
                    });
                }
            }
        }
        self.quota.merge(Quota {
            five_hour: five,
            seven_day: week,
            cleared_at: 0,
        });
    }
}

fn read_json<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    if path.is_symlink() || !path.is_file() {
        return T::default();
    }
    let mut data = Vec::new();
    match File::open(path).and_then(|f| f.take(65537).read_to_end(&mut data)) {
        Ok(n) if n <= 65536 => serde_json::from_slice(&data).unwrap_or_default(),
        _ => T::default(),
    }
}

fn private_file() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
}

fn lock_cache(path: &Path) -> Option<File> {
    if path.is_symlink() {
        return None;
    }
    let file = private_file()
        .read(true)
        .create(true)
        .truncate(false)
        .open(path)
        .ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    for _ in 0..10 {
        match file.try_lock() {
            Ok(()) => return Some(file),
            Err(fs::TryLockError::WouldBlock) => {
                std::thread::sleep(std::time::Duration::from_millis(2))
            }
            Err(_) => break,
        }
    }
    None
}

fn save(path: &Path, data: &[u8]) -> io::Result<()> {
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = private_file().create_new(true).open(&temp)?;
    let result = file.write_all(data);
    drop(file);
    result
        .and_then(|_| fs::rename(&temp, path))
        .inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })
}

#[derive(Default)]
pub struct UsageSegment {
    codexbar_sync: bool,
}

impl UsageSegment {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_options(mut self, options: &HashMap<String, serde_json::Value>) -> Self {
        self.codexbar_sync = options.get("codexbar_sync").and_then(|v| v.as_bool()) == Some(true);
        self
    }

    fn get_circle_icon(utilization: f64) -> String {
        let percent = (utilization.clamp(0.0, 1.0) * 100.0) as u8;
        match percent {
            0..=12 => "\u{f0a9e}".to_string(),  // circle_slice_1
            13..=25 => "\u{f0a9f}".to_string(), // circle_slice_2
            26..=37 => "\u{f0aa0}".to_string(), // circle_slice_3
            38..=50 => "\u{f0aa1}".to_string(), // circle_slice_4
            51..=62 => "\u{f0aa2}".to_string(), // circle_slice_5
            63..=75 => "\u{f0aa3}".to_string(), // circle_slice_6
            76..=87 => "\u{f0aa4}".to_string(), // circle_slice_7
            _ => "\u{f0aa5}".to_string(),       // circle_slice_8
        }
    }

    fn claude_config_dir() -> Option<PathBuf> {
        if let Ok(dir) = std::env::var("CLAUDE_CONFIG_DIR") {
            let trimmed = dir.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(trimmed));
            }
        }
        dirs::home_dir().map(|home| home.join(".claude"))
    }

    fn collect_at(&self, input: &InputData, home: &Path, now: i64) -> SegmentData {
        let dir = home.join("ccline");
        let path = dir.join(CACHE_NAME);
        let mut shared = Quota::default();
        if self.codexbar_sync {
            let bridge = home.join("codexbar-usage");
            if !bridge.is_symlink() {
                shared = read_json(&bridge.join("claude-quota.json"));
                shared.validate(now);
            }
        }
        let mut cache = Cache::default();
        if !dir.is_symlink() && fs::create_dir_all(&dir).is_ok() {
            let lock = dir.join(".native_usage.lock");
            // 短暂竞争只影响本次落盘, 状态栏不能无限等待其他终端
            let guard = lock_cache(&lock);
            cache = read_json(&path);
            let old = serde_json::to_vec(&cache).ok();
            cache.codexbar_sync = self.codexbar_sync;
            cache.observe(input, now, shared);
            if guard.is_some() {
                if let Ok(data) = serde_json::to_vec(&cache) {
                    if old.as_ref() != Some(&data) {
                        let _ = save(&path, &data);
                    }
                }
            }
        } else {
            cache.observe(input, now, shared);
        }
        let mut quota = cache.quota;
        quota.merge(shared);
        Self::render(quota, now)
    }

    fn render(quota: Quota, now: i64) -> SegmentData {
        let week = quota.seven_day.map(|s| s.window.used_percentage);
        let five = quota.five_hour.map(|s| {
            if s.window.resets_at <= now {
                0.0
            } else {
                s.window.used_percentage
            }
        });
        let percent = |v: Option<f64>| {
            v.map(|n| format!("{}%", n.round() as u8))
                .unwrap_or_else(|| "--".into())
        };
        let primary = format!("{} {}", percent(week), percent(five));
        let secondary = quota
            .seven_day
            .and_then(|s| DateTime::from_timestamp(s.window.resets_at, 0))
            .map(|date| {
                let mut local = date.with_timezone(&Local);
                if local.minute() > 45 {
                    local += Duration::hours(1);
                }
                format!("· {}-{}-{}", local.month(), local.day(), local.hour())
            })
            .unwrap_or_default();
        let mut metadata = HashMap::new();
        if let Some(v) = week {
            metadata.insert("dynamic_icon".into(), Self::get_circle_icon(v / 100.0));
            metadata.insert("seven_day_utilization".into(), v.to_string());
        }
        if let Some(v) = five {
            metadata.insert("five_hour_utilization".into(), v.to_string());
        }
        SegmentData {
            primary,
            secondary,
            metadata,
        }
    }
}

impl Segment for UsageSegment {
    fn collect(&self, input: &InputData) -> Option<SegmentData> {
        let now = Utc::now().timestamp();
        if let Some(home) = Self::claude_config_dir() {
            return Some(self.collect_at(input, &home, now));
        }
        let mut cache = Cache::default();
        cache.observe(input, now, Quota::default());
        Some(Self::render(cache.quota, now))
    }

    fn id(&self) -> SegmentId {
        SegmentId::Usage
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const T: i64 = 1_800_000_000;
    const END: i64 = T + 86000;

    struct Home(PathBuf);

    impl Home {
        fn new() -> Self {
            static ID: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "ccline-usage-{}-{}",
                std::process::id(),
                ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            fs::create_dir(path.join("ccline")).unwrap();
            Self(path)
        }

        fn read(&self) -> Cache {
            serde_json::from_slice(&fs::read(self.0.join("ccline").join(CACHE_NAME)).unwrap())
                .unwrap()
        }

        fn show(&self, value: &InputData, at: i64, sync: bool) -> String {
            UsageSegment::new()
                .with_options(&HashMap::from([("codexbar_sync".into(), sync.into())]))
                .collect_at(value, &self.0, at)
                .primary
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    fn input(session: &str, week: Option<f64>, five: Option<f64>) -> InputData {
        serde_json::from_value(json!({
            "session_id": session,
            "rate_limits": {
                "five_hour": {"used_percentage": five, "resets_at": T + 3600},
                "seven_day": {"used_percentage": week, "resets_at": END}
            }
        }))
        .unwrap()
    }

    #[test]
    fn missing_invalid_and_independently_expired_windows() {
        let home = Home::new();
        let empty = InputData::default();
        fs::write(
            home.0.join("ccline/.api_usage_cache.json"),
            r#"{"five_hour_utilization":88,"seven_day_utilization":77}"#,
        )
        .unwrap();
        assert_eq!(home.show(&empty, T, false), "-- --");
        let malformed = serde_json::from_value(json!({"rate_limits":{
            "five_hour": {"used_percentage": false, "resets_at": T+20},
            "seven_day": {"used_percentage": 19.5, "resets_at": END}
        }}))
        .unwrap();
        assert_eq!(home.show(&malformed, T, false), "20% --");
        assert_eq!(
            home.show(&input("a", Some(120.), Some(-5.)), T + 1, false),
            "20% --"
        );
        assert_eq!(
            home.show(&input("a", None, Some(33.)), T + 2, false),
            "20% 33%"
        );
        assert_eq!(home.show(&empty, T + 3600, false), "20% 0%");
        assert_eq!(home.show(&empty, END, false), "-- 0%");
        let next = serde_json::from_value(json!({"rate_limits":{
            "five_hour": {"used_percentage": 43, "resets_at": END+FIVE_HOURS},
            "seven_day": {"used_percentage": 1, "resets_at": (END+WEEK)*1000}
        }}))
        .unwrap();
        assert_eq!(home.show(&next, END, false), "-- 43%");
    }

    #[test]
    fn same_week_reset_survives_stale_session_redraws() {
        let home = Home::new();
        let active = input("active", Some(99.), Some(81.));
        let old = input("idle", Some(96.), None);
        let zero = input("active", Some(0.), Some(0.));
        assert_eq!(home.show(&old, T, false), "96% --");
        assert_eq!(home.show(&active, T + 1, false), "99% 81%");
        assert_eq!(home.show(&zero, T + 2, false), "99% 81%");
        assert_eq!(home.show(&zero, T + 130, false), "99% 81%");
        assert_eq!(
            home.show(&input("active", Some(5.), None), T + 135, false),
            "5% 0%"
        );
        assert_eq!(home.show(&old, T + 140, false), "5% 0%");
        assert_eq!(
            home.show(&input("unseen", Some(92.), None), T + 150, false),
            "5% 0%"
        );
        let quota = home.read().quota;
        assert_eq!(quota.cleared_at, T + 2);
        assert_eq!(quota.seven_day.unwrap().observed_at, T + 135);
        assert_eq!(quota.five_hour.unwrap().observed_at, T + 2);
    }

    #[test]
    fn brief_zero_and_duplicate_redraw_do_not_confirm_a_reset() {
        let home = Home::new();
        let prior = input("active", Some(80.), Some(12.));
        home.show(&prior, T, false);
        home.show(&input("active", Some(0.), Some(0.)), T + 5, false);
        home.show(&prior, T + 6, false);
        assert_eq!(
            home.show(&input("active", Some(74.), Some(9.)), T + 130, false),
            "80% 12%"
        );
        assert_eq!(home.read().quota.seven_day.unwrap().observed_at, T);
    }

    #[test]
    fn shared_quota_is_opt_in_and_never_echoed_to_native_cache() {
        let home = Home::new();
        let bridge = home.0.join("codexbar-usage");
        fs::create_dir(&bridge).unwrap();
        fs::write(
            bridge.join("claude-quota.json"),
            json!({
                "cleared_at": T+10,
                "seven_day": {"used_percentage":5,"observed_at":T+20,"resets_at":END},
                "five_hour": {"used_percentage":35,"observed_at":T+20,"resets_at":T+3600}
            })
            .to_string(),
        )
        .unwrap();
        let fresh = Home::new();
        fs::create_dir(fresh.0.join("codexbar-usage")).unwrap();
        fs::copy(
            bridge.join("claude-quota.json"),
            fresh.0.join("codexbar-usage/claude-quota.json"),
        )
        .unwrap();
        let idle = input("idle", Some(96.), None);
        assert_eq!(fresh.show(&idle, T + 20, true), "5% 35%");
        assert_eq!(fresh.read().quota, Quota::default());
        assert_eq!(fresh.show(&idle, T + 21, false), "-- --");
        let prior = input("local", Some(92.), Some(77.));
        home.show(&prior, T, false);
        assert_eq!(home.show(&prior, T + 21, false), "92% 77%");
        let original = home.read().quota;
        assert_eq!(home.show(&prior, T + 22, true), "5% 35%");
        assert_eq!(home.read().quota, original);
        assert!(home.read().codexbar_sync);
        let next = input("local", Some(6.), Some(39.));
        assert_eq!(home.show(&next, T + 23, true), "6% 39%");
        assert_eq!(home.show(&InputData::default(), T + 24, false), "6% 39%");
        assert!(!home.read().codexbar_sync);
        assert_eq!(
            Home::new().show(&InputData::default(), T + 24, true),
            "-- --"
        );
    }

    #[test]
    fn fresh_zero_is_confirmed_only_after_another_response() {
        let home = Home::new();
        home.show(&input("active", Some(90.), Some(77.)), T, false);
        let zero = |requests| {
            serde_json::from_value(json!({
                "session_id": "active",
                "prompt_cache": {"requests":requests},
                "rate_limits": {
                    "five_hour":{"used_percentage":0,"resets_at":T+3600},
                    "seven_day":{"used_percentage":0,"resets_at":END}
                }
            }))
            .unwrap()
        };
        assert_eq!(home.show(&zero(2), T + 5, false), "90% 77%");
        assert_eq!(home.show(&zero(2), T + 130, false), "90% 77%");
        assert_eq!(home.show(&zero(3), T + 135, false), "0% 0%");
        assert_eq!(home.read().quota.cleared_at, T + 5);
    }

    #[test]
    fn bounded_cache_and_unavailable_lock_do_not_block_rendering() {
        let home = Home::new();
        let dir = home.0.join("ccline");
        let path = dir.join(CACHE_NAME);
        fs::write(&path, vec![b' '; 65537]).unwrap();
        let _lock = lock_cache(&dir.join(".native_usage.lock")).unwrap();
        assert_eq!(
            home.show(&input("a", Some(1.), Some(22.)), T, false),
            "1% 22%"
        );
        assert_eq!(fs::metadata(path).unwrap().len(), 65537);
    }

    #[test]
    fn concurrent_windows_share_only_accepted_native_fields() {
        let home = Home::new();
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            for value in [
                input("private_week", Some(33.), None),
                input("private_five", None, Some(45.)),
            ] {
                let home = &home;
                let barrier = &barrier;
                scope.spawn(move || {
                    barrier.wait();
                    home.show(&value, T, false);
                });
            }
        });
        assert_eq!(home.show(&InputData::default(), T + 1, false), "33% 45%");
        let path = home.0.join("ccline").join(CACHE_NAME);
        assert!(!fs::read_to_string(&path).unwrap().contains("private_"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o077, 0);
        }
    }
}
