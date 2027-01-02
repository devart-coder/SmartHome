use esp_idf_svc::http::client::{Configuration, EspHttpConnection};
use serde::Deserialize;

#[derive(Deserialize, Debug)]
struct GraphQlResponse {
    data: WeatherData,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct WeatherData {
    weather_by_point: WeatherPoint,
}

#[derive(Deserialize, Debug)]
struct WeatherPoint {
    now: NowWeather,
}
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NowWeather {
    pub temperature: i32,
    pub condition: String,
    pub wind_speed: f32,
}

//Short: температуру, код состояния и ветер.

// All:
// • temperature — фактическая температура воздуха (°C).
// • feelsLike — ощущаемая температура (°C).
// • condition — код погодного явления (clear, cloudy, rain, snow, thunderstorm и др.).
// • icon — название стандартной иконки Яндекса.
// • cloudiness — облачность (текстовый/enum статус или процент).
// • humidity — относительная влажность воздуха (%).
// • pressure — атмосферное давление (в мм рт. ст. или гПа — pressureInMm / pressureInPa).
// • windSpeed — скорость ветра (м/с).
// • windGust — скорость порывов ветра (м/с).
// • windDirection — направление ветра (N, NW, SE и т.д.).
// • precType и precStrength — тип (дождь, снег, град) и интенсивность осадков.
// • isThunder — есть ли гроза (true / false).
// • uvIndex — УФ-индекс (на ряде тарифов/полей прогноза).
// • daytime — светлое или темное время суток (DAY / NIGHT, удобно для смены иконки солнца на луну).

// pub fn fetch_yandex_weather(api_key: &str, lat: f32, lon: f32) -> anyhow::Result<NowWeather> {
//     // 1. Настройка HTTPS-клиента с использованием встроенного бандла сертификатов ESP-IDF
//     let config = Configuration {
//         crt_bundle_attach: Some(esp_idf_svc::sys::esp_crt_bundle_attach),
//         ..Default::default()
//     };
//     let connection = EspHttpConnection::new(&config)?;
//     let mut client = Configuration::wrap(connection);
//
//     // 2. Формируем компактный GraphQL-запрос (экономим трафик и RAM)
//     let body = format!(
//         r#"{{"query":"{{ weatherByPoint(request: {{ lat: {}, lon: {} }}) {{ now {{ temperature condition windSpeed }} }} }}"}}"#,
//         lat, lon
//     );
//
//     let headers = [
//         ("Content-Type", "application/json"),
//         ("X-Yandex-Weather-Key", api_key),
//     ];
//
//     // 3. Отправляем POST-запрос
//     let mut request = client.post("https://yandex.ru", &headers)?;
//     request.write_all(body.as_bytes())?;
//     request.flush()?;
//
//     let mut response = request.submit()?;
//     if response.status() != 200 {
//         anyhow::bail!("HTTP error: {}", response.status());
//     }
//
//     // 4. Читаем ответ в небольшой буфер (ответ весит ~120-150 байт)
//     let mut buf = [0u8; 512];
//     let bytes_read = embedded_svc::io::Read::read(&mut response, &mut buf)?;
//     let parsed: GraphQlResponse = serde_json::from_slice(&buf[..bytes_read])?;
//
//     Ok(parsed.data.weather_by_point.now)
// }
