use std::time::Duration;

/// Built-in coordinates for major Mongolian cities so weather works without an extra geocoding hop.
fn known_mongolian_city_coords(city: &str) -> Option<(&'static str, f64, f64)> {
    let low = city.trim().to_lowercase();
    let table: &[(&[&str], &'static str, f64, f64)] = &[
        (&["улаанбаатар", "уб", "ulaanbaatar", "ub"], "Улаанбаатар", 47.9184, 106.9177),
        (&["дархан", "darkhan"], "Дархан", 49.4867, 105.9228),
        (&["эрдэнэт", "erdenet"], "Эрдэнэт", 49.0333, 104.0833),
        (&["чойбалсан", "choibalsan"], "Чойбалсан", 48.0726, 114.5326),
        (&["мөрөн", "мурун", "moron", "murun"], "Мөрөн", 49.6342, 100.1625),
        (&["ховд", "khovd"], "Ховд", 48.0056, 91.6419),
        (&["өлгий", "olgii", "ulgii"], "Өлгий", 48.9683, 89.9625),
        (&["даланзадгад", "dalanzadgad"], "Даланзадгад", 43.5708, 104.4250),
        (&["арвайхээр", "arvaikheer"], "Арвайхээр", 46.2639, 102.7750),
        (&["баянхонгор", "bayankhongor"], "Баянхонгор", 46.1944, 100.7181),
        (&["цэцэрлэг", "tsetserleg"], "Цэцэрлэг", 47.4750, 101.4542),
        (&["сүхбаатар", "sukhbaatar"], "Сүхбаатар", 50.2314, 106.2078),
        (&["улиастай", "uliastai"], "Улиастай", 47.7417, 96.8444),
        (&["алтай", "altai"], "Алтай", 46.3722, 96.2583),
        (&["зуунмод", "zuunmod"], "Зуунмод", 47.7069, 106.9528),
    ];
    for (keys, label, lat, lon) in table {
        if keys.iter().any(|k| low.contains(k)) {
            return Some((label, *lat, *lon));
        }
    }
    None
}

fn wmo_code_to_mn(code: i64) -> &'static str {
    match code {
        0 => "цэлмэг",
        1 | 2 => "багавтар үүлтэй",
        3 => "үүлтэй",
        45 | 48 => "манантай",
        51 | 53 | 55 => "шивэр бороотой",
        61 | 63 | 65 => "бороотой",
        71 | 73 | 75 | 77 => "цастай",
        80..=82 => "аадар бороотой",
        85 | 86 => "цасан шуургатай",
        95..=99 => "аянга цахилгаантай",
        _ => "тогтуун",
    }
}

/// Fetch live current weather from Open-Meteo (no API key required) and return a natural
/// Mongolian spoken summary such as:
/// "Улаанбаатарт одоо -12 градус, цэлмэг, салхи 3 м/с байна."
pub fn fetch_live_weather_mn(city: &str) -> Result<String, String> {
    let target = if city.trim().is_empty() {
        "Улаанбаатар"
    } else {
        city.trim()
    };

    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(6)))
        .build()
        .new_agent();

    let (display_city, lat, lon) = if let Some((lbl, la, lo)) = known_mongolian_city_coords(target) {
        (lbl.to_string(), la, lo)
    } else {
        let geo_url = format!(
            "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=en&format=json",
            crate::intent::percent_encode_query(target)
        );
        let body = agent
            .get(&geo_url)
            .call()
            .map_err(|e| format!("Цаг агаарын сервертэй холбогдож чадсангүй: {}", e))?
            .into_body()
            .read_to_string()
            .map_err(|e| e.to_string())?;
        let val: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
        let first = val
            .get("results")
            .and_then(|r| r.as_array())
            .and_then(|a| a.first())
            .ok_or_else(|| format!("«{}» хот олдсонгүй.", target))?;
        let name = first.get("name").and_then(|v| v.as_str()).unwrap_or(target);
        let la = first.get("latitude").and_then(|v| v.as_f64()).ok_or("Өргөрөг олдсонгүй")?;
        let lo = first.get("longitude").and_then(|v| v.as_f64()).ok_or("Уртраг олдсонгүй")?;
        (name.to_string(), la, lo)
    };

    let wx_url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,weather_code,wind_speed_10m&wind_speed_unit=ms",
        lat, lon
    );
    let body = agent
        .get(&wx_url)
        .call()
        .map_err(|e| format!("Цаг агаарын мэдээ татаж чадсангүй: {}", e))?
        .into_body()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let val: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let cur = val.get("current").ok_or("Цаг агаарын өгөгдөл хоосон байна")?;
    let temp = cur.get("temperature_2m").and_then(|v| v.as_f64()).unwrap_or(0.0).round() as i64;
    let wind = cur.get("wind_speed_10m").and_then(|v| v.as_f64()).unwrap_or(0.0).round() as i64;
    let code = cur.get("weather_code").and_then(|v| v.as_i64()).unwrap_or(0);
    let cond = wmo_code_to_mn(code);

    Ok(format!(
        "{}-т одоо {} градус, {}, салхи {} м/с байна.",
        display_city, temp, cond, wind
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_mongolian_cities_and_wmo_codes() {
        assert_eq!(known_mongolian_city_coords("Улаанбаатар").unwrap().0, "Улаанбаатар");
        assert_eq!(known_mongolian_city_coords("Дархан").unwrap().0, "Дархан");
        assert_eq!(wmo_code_to_mn(0), "цэлмэг");
        assert_eq!(wmo_code_to_mn(71), "цастай");
    }
}

