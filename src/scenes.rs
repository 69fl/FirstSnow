use crate::rng::{gregorian_to_lunar, local_now, next_gregorian_day};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SceneID {
    Snow,
    Countdown,
    LunarNewYear,
    Sakura,
    Rain,
    Qixi,
    Fireworks,
    MidAutumn,
    Autumn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fall {
    None,
    Snow,
    Petals,
    Leaves,
    Rain,
}

impl Fall {
    pub fn piles(self) -> bool {
        matches!(self, Fall::Snow | Fall::Petals | Fall::Leaves)
    }

    pub fn density(self) -> (f32, f32, f32) {
        match self {
            Fall::Snow => (1.0, 1.0, 1.0),
            Fall::Petals => (0.30, 0.28, 0.30),
            Fall::Leaves => (0.14, 0.10, 0.12),
            Fall::Rain => (0.55, 0.60, 0.50),
            Fall::None => (0.0, 0.0, 0.0),
        }
    }

    pub fn amount_name(self) -> Option<&'static str> {
        match self {
            Fall::Snow => Some("雪量"),
            Fall::Rain => Some("雨量"),
            Fall::Petals => Some("落花"),
            Fall::Leaves => Some("落叶"),
            Fall::None => None,
        }
    }

    pub fn pile_name(self) -> &'static str {
        match self {
            Fall::Petals => "窗口落花",
            Fall::Leaves => "窗口落叶",
            _ => "窗口积雪",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Species {
    Snowman = 0,
    Yukata = 1,
    Lion = 2,
    Rabbit = 3,
    Mejiro = 4,
    Frog = 5,
    Squirrel = 6,
    Magpie = 7,
}

impl SceneID {
    pub const ALL: [SceneID; 9] = [
        SceneID::Snow,
        SceneID::Sakura,
        SceneID::Rain,
        SceneID::Fireworks,
        SceneID::Autumn,
        SceneID::Countdown,
        SceneID::LunarNewYear,
        SceneID::Qixi,
        SceneID::MidAutumn,
    ];

    pub fn key(self) -> &'static str {
        match self {
            SceneID::Snow => "snow",
            SceneID::Countdown => "countdown",
            SceneID::LunarNewYear => "lunarNewYear",
            SceneID::Sakura => "sakura",
            SceneID::Rain => "rain",
            SceneID::Qixi => "qixi",
            SceneID::Fireworks => "fireworks",
            SceneID::MidAutumn => "midAutumn",
            SceneID::Autumn => "autumn",
        }
    }

    pub fn from_key(s: &str) -> Option<SceneID> {
        Self::ALL.into_iter().find(|id| id.key() == s)
    }

    pub fn name(self) -> &'static str {
        match self {
            SceneID::Snow => "初雪",
            SceneID::Countdown => "跨年",
            SceneID::LunarNewYear => "新春",
            SceneID::Sakura => "花吹雪",
            SceneID::Rain => "梅雨",
            SceneID::Qixi => "七夕",
            SceneID::Fireworks => "花火大会",
            SceneID::MidAutumn => "中秋",
            SceneID::Autumn => "红叶",
        }
    }

    pub fn season_hint(self) -> &'static str {
        match self {
            SceneID::Snow => "12月至3月中 · 雪人住进任务栏",
            SceneID::Sakura => "3月中至4月 · 阵风卷起花吹雪",
            SceneID::Rain => "5月至7月下旬 · 雨珠青蛙与萤火",
            SceneID::Fireworks => "7月下旬至8月 · 尺玉压轴烟火大会",
            SceneID::Autumn => "9月至11月 · 松鼠落叶堆与万圣节",
            SceneID::Countdown => "12月31日 · 零点光点倒数迎新年",
            SceneID::LunarNewYear => "除夕至元宵 · 灯笼鞭炮与醒狮采青",
            SceneID::Qixi => "农历七月初七 · 银河喜鹊搭桥相会",
            SceneID::MidAutumn => "农历八月十五 · 满月桂花与玉兔",
        }
    }

    pub fn residents_name(self) -> &'static str {
        match self {
            SceneID::Snow | SceneID::Countdown => "雪人",
            SceneID::LunarNewYear => "醒狮",
            SceneID::Sakura => "绣眼鸟",
            SceneID::Rain => "青蛙",
            SceneID::Qixi => "喜鹊",
            SceneID::Fireworks => "浴衣小孩",
            SceneID::MidAutumn => "玉兔",
            SceneID::Autumn => "松鼠",
        }
    }

    pub fn coach_hint(self) -> &'static str {
        match self {
            SceneID::Snow => "按住 Alt 点击扔雪球 · 拖动雪人可拎起甩飞 · 晃动窗口抖落积雪",
            SceneID::Countdown => "12 月 31 日午夜自动光点倒数并燃放烟花 · 按住 Alt 点击放烟花/雪球",
            SceneID::LunarNewYear => "按住 Alt 吊起生菜青引醒狮来采 · 按住 Alt 点击点一串鞭炮",
            SceneID::Sakura => "按住 Alt 举起樱花枝招引绣眼鸟 · 按住 Alt 点击撒一把花瓣",
            SceneID::Rain => "按住 Alt 撑伞供青蛙躲雨 · 按住 Alt 点击放出萤火虫",
            SceneID::Qixi => "按住 Alt 唤喜鹊搭鹊桥 · 按住 Alt 点击在竹枝挂愿望签",
            SceneID::Fireworks => "按住 Alt 点线香花火 · 按住 Alt 长按蓄力放一发大烟花",
            SceneID::MidAutumn => "按住 Alt 提兔子灯引玉兔跟随 · 按住 Alt 点击丢一块月饼",
            SceneID::Autumn => "按住 Alt 拿耙子扫落叶成堆 · 按住 Alt 点击丢橡果引松鼠",
        }
    }

    pub fn fall(self) -> Fall {
        match self {
            SceneID::Snow | SceneID::Countdown => Fall::Snow,
            SceneID::Sakura => Fall::Petals,
            SceneID::Autumn => Fall::Leaves,
            SceneID::Rain => Fall::Rain,
            SceneID::LunarNewYear | SceneID::Qixi | SceneID::Fireworks | SceneID::MidAutumn => {
                Fall::None
            }
        }
    }

    pub fn pile_material(self) -> f32 {
        match self {
            SceneID::LunarNewYear => 1.0,
            SceneID::Sakura => 2.0,
            SceneID::Autumn => 3.0,
            _ => 0.0,
        }
    }

    pub fn has_lights(self) -> bool {
        matches!(self, SceneID::Snow | SceneID::Countdown)
    }

    pub fn has_carols(self) -> bool {
        matches!(self, SceneID::Snow | SceneID::Countdown)
    }

    pub fn has_firework_sfx(self) -> bool {
        matches!(self, SceneID::Fireworks | SceneID::Countdown | SceneID::LunarNewYear)
    }

    pub fn species(self) -> Option<Species> {
        match self {
            SceneID::Snow | SceneID::Countdown => Some(Species::Snowman),
            SceneID::Fireworks => Some(Species::Yukata),
            SceneID::LunarNewYear => Some(Species::Lion),
            SceneID::MidAutumn => Some(Species::Rabbit),
            SceneID::Sakura => Some(Species::Mejiro),
            SceneID::Rain => Some(Species::Frog),
            SceneID::Autumn => Some(Species::Squirrel),
            SceneID::Qixi => Some(Species::Magpie),
        }
    }

    pub fn for_today() -> SceneID {
        let now = local_now();
        Self::for_date(now.year, now.month, now.day)
    }

    pub fn for_date(year: i32, month: u8, day: u8) -> SceneID {
        if (month == 12 && day == 31) || (month == 1 && day == 1) {
            return SceneID::Countdown;
        }
        let lunar = gregorian_to_lunar(year, month, day);
        if !lunar.is_leap {
            if lunar.month == 1 && lunar.day <= 15 {
                return SceneID::LunarNewYear;
            }
            if lunar.month == 7 && (5..=7).contains(&lunar.day) {
                return SceneID::Qixi;
            }
            if lunar.month == 8 && (12..=17).contains(&lunar.day) {
                return SceneID::MidAutumn;
            }
        }
        let (ny, nm, nd) = next_gregorian_day(year, month, day);
        let tomorrow = gregorian_to_lunar(ny, nm, nd);
        if !tomorrow.is_leap && tomorrow.month == 1 && tomorrow.day == 1 {
            return SceneID::LunarNewYear;
        }
        match (month, day) {
            (3, 15..=31) | (4, _) => SceneID::Sakura,
            (5, _) | (6, _) | (7, 1..=20) => SceneID::Rain,
            (7, _) | (8, _) => SceneID::Fireworks,
            (9, _) | (10, _) | (11, _) => SceneID::Autumn,
            _ => SceneID::Snow,
        }
    }

    pub fn is_lantern_festival_today() -> bool {
        let now = local_now();
        let l = gregorian_to_lunar(now.year, now.month, now.day);
        !l.is_leap && l.month == 1 && l.day >= 13 && l.day <= 15
    }

    pub fn is_halloween_today() -> bool {
        let now = local_now();
        now.month == 10 && now.day >= 25
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_festival_dates() {
        // 2026 Spring Festival = 2026-02-17, Eve = 2026-02-16, Lantern = 2026-03-03
        assert_eq!(SceneID::for_date(2026, 2, 16), SceneID::LunarNewYear);
        assert_eq!(SceneID::for_date(2026, 2, 17), SceneID::LunarNewYear);
        assert_eq!(SceneID::for_date(2026, 3, 3), SceneID::LunarNewYear);
        // 2026 Qixi = 2026-08-19
        assert_eq!(SceneID::for_date(2026, 8, 19), SceneID::Qixi);
        // 2026 Mid-Autumn = 2026-09-25
        assert_eq!(SceneID::for_date(2026, 9, 25), SceneID::MidAutumn);
        // Dec 31 & Jan 1 Countdown
        assert_eq!(SceneID::for_date(2026, 12, 31), SceneID::Countdown);
        assert_eq!(SceneID::for_date(2027, 1, 1), SceneID::Countdown);
        // Seasons
        assert_eq!(SceneID::for_date(2026, 4, 1), SceneID::Sakura);
        assert_eq!(SceneID::for_date(2026, 6, 10), SceneID::Rain);
        assert_eq!(SceneID::for_date(2026, 8, 1), SceneID::Fireworks);
        assert_eq!(SceneID::for_date(2026, 10, 15), SceneID::Autumn);
        assert_eq!(SceneID::for_date(2026, 1, 20), SceneID::Snow);
    }
}
