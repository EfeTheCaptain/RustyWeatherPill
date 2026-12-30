//! Language mechanism for Turkish/English localization.
//! Pattern: matches theme.rs:130 `static STYLE: Mutex<...>`

use std::sync::Mutex;
use windows::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Tr,
}

#[derive(Clone, Copy)]
pub struct Texts {
    pub loading: &'static str,
    pub err: &'static str,
    pub loading_forecast: &'static str,
    pub no_forecast: &'static str,
    pub next_24_hours: &'static str,
    pub menu_force_update: &'static str,
    pub menu_clear_cache: &'static str,
    pub menu_settings: &'static str,
    pub menu_exit: &'static str,
    pub tooltip_fmt: &'static str,
    pub sec_location: &'static str,
    pub sec_position: &'static str,
    pub sec_appearance: &'static str,
    pub lbl_city: &'static str,
    pub lbl_offset_x: &'static str,
    pub lbl_offset_y: &'static str,
    pub lbl_font_family: &'static str,
    pub lbl_font_size: &'static str,
    pub lbl_graph_scale: &'static str,
    pub lbl_graph_text_size: &'static str,
    pub lbl_ui_size: &'static str,
    pub lbl_language: &'static str,
    pub lbl_show_pill: &'static str,
    pub lbl_start_windows: &'static str,
    pub combo_auto: &'static str,
    pub combo_english: &'static str,
    pub combo_turkish: &'static str,
    pub small: &'static str,
    pub medium: &'static str,
    pub large: &'static str,
    pub cancel: &'static str,
    pub save: &'static str,
    pub saved: &'static str,
    pub tip: &'static str,
    pub city_required: &'static str,
    pub wd_unknown: &'static str,
    pub wd_clear: &'static str,
    pub wd_mainly_clear: &'static str,
    pub wd_partly_cloudy: &'static str,
    pub wd_overcast: &'static str,
    pub wd_fog: &'static str,
    pub wd_drizzle: &'static str,
    pub wd_freezing_drizzle: &'static str,
    pub wd_rain: &'static str,
    pub wd_freezing_rain: &'static str,
    pub wd_snow: &'static str,
    pub wd_snow_grains: &'static str,
    pub wd_rain_showers: &'static str,
    pub wd_snow_showers: &'static str,
    pub wd_thunder: &'static str,
    pub wd_thunder_hail: &'static str,
    pub lbl_graph_bold: &'static str,
    pub btn_7day: &'static str,
    pub btn_24h: &'static str,
    pub daily_title: &'static str,
    pub today: &'static str,
    pub day_mon: &'static str,
    pub day_tue: &'static str,
    pub day_wed: &'static str,
    pub day_thu: &'static str,
    pub day_fri: &'static str,
    pub day_sat: &'static str,
    pub day_sun: &'static str,
    pub t_max: &'static str,
    pub t_min: &'static str,
}

pub const EN: Texts = Texts {
    loading: "Loading...",
    err: "Err",
    loading_forecast: "Loading forecast...",
    no_forecast: "No forecast available",
    next_24_hours: "Next 24 hours",
    menu_force_update: "Force Update",
    menu_clear_cache: "Clear Cache",
    menu_settings: "Settings",
    menu_exit: "Exit",
    tooltip_fmt: "{} {}°C, {}% precip",
    sec_location: "LOCATION",
    sec_position: "WIDGET POSITION",
    sec_appearance: "APPEARANCE",
    lbl_city: "City",
    lbl_offset_x: "Horizontal offset",
    lbl_offset_y: "Vertical offset",
    lbl_font_family: "Font family",
    lbl_font_size: "Font size (pt)",
    lbl_graph_scale: "Graph scale",
    lbl_graph_text_size: "Graph text size",
    lbl_ui_size: "Interface size",
    lbl_language: "Language",
    lbl_show_pill: "Show pill in taskbar",
    lbl_start_windows: "Start with Windows",
    combo_auto: "Auto",
    combo_english: "English",
    combo_turkish: "Turkish",
    small: "Small",
    medium: "Medium",
    large: "Large",
    cancel: "Cancel",
    save: "Save changes",
    saved: "Saved",
    tip: "Tip: Drag the pill to reposition it. Left-click opens the forecast.",
    city_required: "City is required.",
    wd_unknown: "Unknown",
    wd_clear: "Clear",
    wd_mainly_clear: "Mainly clear",
    wd_partly_cloudy: "Partly cloudy",
    wd_overcast: "Overcast",
    wd_fog: "Fog",
    wd_drizzle: "Drizzle",
    wd_freezing_drizzle: "Freezing drizzle",
    wd_rain: "Rain",
    wd_freezing_rain: "Freezing rain",
    wd_snow: "Snow",
    wd_snow_grains: "Snow grains",
    wd_rain_showers: "Rain showers",
    wd_snow_showers: "Snow showers",
    wd_thunder: "Thunderstorm",
    wd_thunder_hail: "Thunderstorm with hail",
    lbl_graph_bold: "Graph text bold",
    btn_7day: "7 days",
    btn_24h: "24 hours",
    daily_title: "7-Day Forecast",
    today: "Today",
    day_mon: "Mon",
    day_tue: "Tue",
    day_wed: "Wed",
    day_thu: "Thu",
    day_fri: "Fri",
    day_sat: "Sat",
    day_sun: "Sun",
    t_max: "Max",
    t_min: "Min",
};

pub const TR: Texts = Texts {
    loading: "Yükleniyor...",
    err: "Hata",
    loading_forecast: "Tahmin yükleniyor...",
    no_forecast: "Tahmin yok",
    next_24_hours: "Sonraki 24 saat",
    menu_force_update: "Şimdi Güncelle",
    menu_clear_cache: "Önbelleği Temizle",
    menu_settings: "Ayarlar",
    menu_exit: "Çıkış",
    tooltip_fmt: "{} {}°C, %{} yağış",
    sec_location: "KONUM",
    sec_position: "PİL KONUMU",
    sec_appearance: "GÖRÜNÜM",
    lbl_city: "Şehir",
    lbl_offset_x: "Yatay konum",
    lbl_offset_y: "Dikey konum",
    lbl_font_family: "Yazı tipi",
    lbl_font_size: "Yazı boyutu (pt)",
    lbl_graph_scale: "Grafik ölçeği",
    lbl_graph_text_size: "Grafik metni boyutu",
    lbl_ui_size: "Arayüz boyutu",
    lbl_language: "Dil",
    lbl_show_pill: "Görev çubuğunda pili göster",
    lbl_start_windows: "Windows ile başlat",
    combo_auto: "Otomatik",
    combo_english: "İngilizce",
    combo_turkish: "Türkçe",
    small: "Küçük",
    medium: "Orta",
    large: "Büyük",
    cancel: "İptal",
    save: "Kaydet",
    saved: "Kaydedildi",
    tip: "İpucu: Pili sürükleyerek taşıyın. Sol tık tahmini açar.",
    city_required: "Şehir gerekli.",
    wd_unknown: "Bilinmiyor",
    wd_clear: "Açık",
    wd_mainly_clear: "Az bulutlu",
    wd_partly_cloudy: "Parçalı bulutlu",
    wd_overcast: "Kapalı",
    wd_fog: "Sis",
    wd_drizzle: "Çisenti",
    wd_freezing_drizzle: "Dondurucu çisenti",
    wd_rain: "Yağmur",
    wd_freezing_rain: "Dondurucu yağmur",
    wd_snow: "Kar",
    wd_snow_grains: "Kar taneleri",
    wd_rain_showers: "Sağanak yağış",
    wd_snow_showers: "Kar sağanağı",
    wd_thunder: "Gök gürültülü fırtına",
    wd_thunder_hail: "Dolu yağışlı fırtına",
    lbl_graph_bold: "Grafik metni kalın",
    btn_7day: "7 gün",
    btn_24h: "24 saat",
    daily_title: "7 Günlük Tahmin",
    today: "Bugün",
    day_mon: "Pzt",
    day_tue: "Sal",
    day_wed: "Çar",
    day_thu: "Per",
    day_fri: "Cum",
    day_sat: "Cmt",
    day_sun: "Paz",
    t_max: "Yüksek",
    t_min: "Düşük",
};

static LANG: Mutex<Lang> = Mutex::new(Lang::En);

pub fn set(l: Lang) {
    *LANG.lock().unwrap() = l;
}

pub fn texts() -> &'static Texts {
    match *LANG.lock().unwrap() {
        Lang::Tr => &TR,
        Lang::En => &EN,
    }
}

/// The active language, for the rare call site that needs to branch on it
/// (e.g. a format string that cannot be a runtime `&str`).
pub fn active() -> Lang {
    *LANG.lock().unwrap()
}

pub fn resolve(setting: &str) -> Lang {
    match setting {
        "Turkish" => Lang::Tr,
        "English" => Lang::En,
        "Auto" => resolve_auto(),
        _ => Lang::En,
    }
}

pub fn resolve_auto() -> Lang {
    // Turkish language ID is 0x1F (TRK)
    let langid = unsafe { GetUserDefaultUILanguage() };
    if (langid & 0x3FF) == 0x1F {
        Lang::Tr
    } else {
        Lang::En
    }
}

pub fn weather_description(code: i32) -> &'static str {
    let lang = *LANG.lock().unwrap();
    if lang == Lang::Tr {
        match code {
            0 => TR.wd_clear,
            1 => TR.wd_mainly_clear,
            2 => TR.wd_partly_cloudy,
            3 => TR.wd_overcast,
            45 | 48 => TR.wd_fog,
            51 | 53 | 55 => TR.wd_drizzle,
            56 | 57 => TR.wd_freezing_drizzle,
            61 | 63 | 65 => TR.wd_rain,
            66 | 67 => TR.wd_freezing_rain,
            71 | 73 | 75 => TR.wd_snow,
            77 => TR.wd_snow_grains,
            80 | 81 | 82 => TR.wd_rain_showers,
            85 | 86 => TR.wd_snow_showers,
            95 => TR.wd_thunder,
            96 | 99 => TR.wd_thunder_hail,
            _ => TR.wd_unknown,
        }
    } else {
        // English: delegate to weather module
        crate::weather::weather_description(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static LANG_TEST: Mutex<()> = Mutex::new(());

    #[test]
    fn texts_is_en_by_default() {
        let _guard = LANG_TEST.lock().unwrap();
        let original = *LANG.lock().unwrap();
        set(Lang::En);
        // Ensure EN is active
        set(Lang::En);
        assert_eq!(texts().loading, "Loading...");
        assert_eq!(texts().menu_settings, "Settings");
        set(original);
    }

    #[test]
    fn texts_switches_to_turkish() {
        let _guard = LANG_TEST.lock().unwrap();
        let original = *LANG.lock().unwrap();
        set(Lang::En);
        set(Lang::Tr);
        assert_eq!(texts().menu_settings, "Ayarlar");
        assert_eq!(texts().loading, "Yükleniyor...");
        set(original);
    }

    #[test]
    fn texts_back_to_english() {
        let _guard = LANG_TEST.lock().unwrap();
        let original = *LANG.lock().unwrap();
        set(Lang::Tr);
        set(Lang::En);
        assert_eq!(texts().menu_settings, "Settings");
        set(original);
    }

    #[test]
    fn weather_description_in_turkish() {
        let _guard = LANG_TEST.lock().unwrap();
        let original = *LANG.lock().unwrap();
        set(Lang::En);
        assert_eq!(weather_description(61), "Rain");
        set(Lang::Tr);
        assert_eq!(weather_description(61), "Yağmur");
        set(original);
    }

    #[test]
    fn weather_description_in_english() {
        let _guard = LANG_TEST.lock().unwrap();
        let original = *LANG.lock().unwrap();
        set(Lang::En);
        // Test a few codes
        assert_eq!(weather_description(0), "Clear");
        assert_eq!(weather_description(45), "Fog");
        assert_eq!(weather_description(95), "Thunderstorm");
        assert_eq!(weather_description(99), "Thunderstorm with hail");
        set(original);
    }

    #[test]
    fn tr_fields_are_non_empty() {
        let _guard = LANG_TEST.lock().unwrap();
        assert!(!TR.loading.is_empty());
        assert!(!TR.err.is_empty());
        assert!(!TR.loading_forecast.is_empty());
        assert!(!TR.no_forecast.is_empty());
        assert!(!TR.next_24_hours.is_empty());
        assert!(!TR.menu_force_update.is_empty());
        assert!(!TR.menu_clear_cache.is_empty());
        assert!(!TR.menu_settings.is_empty());
        assert!(!TR.menu_exit.is_empty());
        assert!(!TR.tooltip_fmt.is_empty());
        assert!(!TR.sec_location.is_empty());
        assert!(!TR.sec_position.is_empty());
        assert!(!TR.sec_appearance.is_empty());
        assert!(!TR.lbl_city.is_empty());
        assert!(!TR.lbl_offset_x.is_empty());
        assert!(!TR.lbl_offset_y.is_empty());
        assert!(!TR.lbl_font_family.is_empty());
        assert!(!TR.lbl_font_size.is_empty());
        assert!(!TR.lbl_graph_scale.is_empty());
        assert!(!TR.lbl_graph_text_size.is_empty());
        assert!(!TR.lbl_ui_size.is_empty());
        assert!(!TR.lbl_language.is_empty());
        assert!(!TR.lbl_start_windows.is_empty());
        assert!(!TR.combo_auto.is_empty());
        assert!(!TR.combo_english.is_empty());
        assert!(!TR.combo_turkish.is_empty());
        assert!(!TR.small.is_empty());
        assert!(!TR.medium.is_empty());
        assert!(!TR.large.is_empty());
        assert!(!TR.cancel.is_empty());
        assert!(!TR.save.is_empty());
        assert!(!TR.tip.is_empty());
        assert!(!TR.city_required.is_empty());
        assert!(!TR.wd_unknown.is_empty());
        assert!(!TR.wd_clear.is_empty());
        assert!(!TR.wd_mainly_clear.is_empty());
        assert!(!TR.wd_partly_cloudy.is_empty());
        assert!(!TR.wd_overcast.is_empty());
        assert!(!TR.wd_fog.is_empty());
        assert!(!TR.wd_drizzle.is_empty());
        assert!(!TR.wd_freezing_drizzle.is_empty());
        assert!(!TR.wd_rain.is_empty());
        assert!(!TR.wd_freezing_rain.is_empty());
        assert!(!TR.wd_snow.is_empty());
        assert!(!TR.wd_snow_grains.is_empty());
        assert!(!TR.wd_rain_showers.is_empty());
        assert!(!TR.wd_snow_showers.is_empty());
        assert!(!TR.wd_thunder.is_empty());
        assert!(!TR.lbl_graph_bold.is_empty());
        assert!(!TR.btn_7day.is_empty());
        assert!(!TR.btn_24h.is_empty());
        assert!(!TR.daily_title.is_empty());
        assert!(!TR.today.is_empty());
        assert!(!TR.day_mon.is_empty());
        assert!(!TR.day_tue.is_empty());
        assert!(!TR.day_wed.is_empty());
        assert!(!TR.day_thu.is_empty());
        assert!(!TR.day_fri.is_empty());
        assert!(!TR.day_sat.is_empty());
        assert!(!TR.day_sun.is_empty());
        assert!(!TR.t_max.is_empty());
        assert!(!TR.t_min.is_empty());
    }

    #[test]
    fn new_fields_non_empty_in_both_en_and_tr() {
        assert!(!EN.saved.is_empty());
        assert!(!TR.saved.is_empty());
        assert!(!EN.lbl_graph_text_size.is_empty());
        assert!(!EN.lbl_start_windows.is_empty());
        assert!(!TR.lbl_start_windows.is_empty());
        assert!(!EN.lbl_graph_bold.is_empty());
        assert!(!EN.btn_7day.is_empty());
        assert!(!EN.btn_24h.is_empty());
        assert!(!EN.daily_title.is_empty());
        assert!(!EN.today.is_empty());
        assert!(!EN.day_mon.is_empty());
        assert!(!EN.day_tue.is_empty());
        assert!(!EN.day_wed.is_empty());
        assert!(!EN.day_thu.is_empty());
        assert!(!EN.day_fri.is_empty());
        assert!(!EN.day_sat.is_empty());
        assert!(!EN.day_sun.is_empty());
        assert!(!EN.t_max.is_empty());
        assert!(!EN.t_min.is_empty());
        assert!(!TR.lbl_graph_text_size.is_empty());
        assert!(!TR.lbl_graph_bold.is_empty());
        assert!(!TR.btn_7day.is_empty());
        assert!(!TR.btn_24h.is_empty());
        assert!(!TR.daily_title.is_empty());
        assert!(!TR.today.is_empty());
        assert!(!TR.day_mon.is_empty());
        assert!(!TR.day_tue.is_empty());
        assert!(!TR.day_wed.is_empty());
        assert!(!TR.day_thu.is_empty());
        assert!(!TR.day_fri.is_empty());
        assert!(!TR.day_sat.is_empty());
        assert!(!TR.day_sun.is_empty());
        assert!(!TR.t_max.is_empty());
        assert!(!TR.t_min.is_empty());
    }

    #[test]
    fn tr_terminology_corrections() {
        assert_eq!(TR.wd_rain_showers, "Sağanak yağış");
        assert_eq!(TR.wd_snow_showers, "Kar sağanağı");
        assert_eq!(TR.wd_thunder, "Gök gürültülü fırtına");
        assert_eq!(TR.wd_thunder_hail, "Dolu yağışlı fırtına");
    }
}