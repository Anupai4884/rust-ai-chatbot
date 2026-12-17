
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::io::{self, Write};

#[derive(Serialize)]
struct Message {
    role: String,
    content: String,
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<Message>,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: Reply,
}

#[derive(Deserialize)]
struct Reply {
    content: String,
}

#[derive(Deserialize)]
struct GeoResponse {
    results: Option<Vec<GeoResult>>,
}

#[derive(Deserialize)]
struct GeoResult {
    name: String,
    latitude: f64,
    longitude: f64,
}

#[derive(Deserialize)]
struct WeatherResponse {
    current: CurrentWeather,
}

#[derive(Deserialize)]
struct CurrentWeather {
    temperature_2m: f64,
    relative_humidity_2m: f64,
    apparent_temperature: f64,
    wind_speed_10m: f64,
    weather_code: i32,
}

fn weather_description(code: i32) -> &'static str {
    match code {
        0 => "Clear sky",
        1 => "Mainly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Foggy",
        51 | 53 | 55 => "Drizzle",
        61 | 63 | 65 => "Rain",
        71 | 73 | 75 => "Snow",
        80 | 81 | 82 => "Rain showers",
        95 | 96 | 99 => "Thunderstorm",
        _ => "Unknown conditions",
    }
}

fn get_weather(
    client: &Client,
    city: &str,
) -> Result<String, Box<dyn std::error::Error>> {

    // Find city coordinates
    let geo = client
        .get("https://geocoding-api.open-meteo.com/v1/search")
        .query(&[
            ("name", city),
            ("count", "1"),
            ("language", "en"),
            ("format", "json"),
        ])
        .send()?
        .error_for_status()?
        .json::<GeoResponse>()?;

    let location = geo
        .results
        .and_then(|results| results.into_iter().next())
        .ok_or("City not found")?;

    // Fetch current weather
    let weather = client
        .get("https://api.open-meteo.com/v1/forecast")
        .query(&[
            ("latitude", location.latitude.to_string()),
            ("longitude", location.longitude.to_string()),
            (
                "current",
                "temperature_2m,relative_humidity_2m,apparent_temperature,wind_speed_10m,weather_code".to_string(),
            ),
        ("timezone", "auto".to_string()),
        ])
        .send()?
        .error_for_status()?
        .json::<WeatherResponse>()?;

    let current = weather.current;

    Ok(format!(
        "Weather in {}:\n\
        Temperature: {}°C\n\
        Feels like: {}°C\n\
        Humidity: {}%\n\
        Wind speed: {} km/h\n\
        Conditions: {}",
        location.name,
        current.temperature_2m,
        current.apparent_temperature,
        current.relative_humidity_2m,
        current.wind_speed_10m,
        weather_description(current.weather_code)
    ))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {

    dotenvy::dotenv().ok();

    let api_key = std::env::var("GROQ_API_KEY")
        .map_err(|_| "GROQ_API_KEY missing from .env file")?;

    let client = Client::new();

    let mut history = vec![Message {
        role: "system".to_string(),
        content: "You are a helpful AI assistant. Give clear and friendly answers."
            .to_string(),
    }];

    println!("================================");
    println!("       RUST AI CHATBOT");
    println!("================================");
    println!("Type 'exit' to quit.");
    println!("Type 'weather in <city>' for live weather.\n");

    loop {
        print!("You: ");
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().read_line(&mut input)?;

        let input = input.trim();

        if input.eq_ignore_ascii_case("exit") {
            println!("AI: Goodbye!");
            break;
        }

        if input.is_empty() {
            continue;
        }

        // Weather command
        if input.to_lowercase().starts_with("weather ") {

            let city_input = input[8..].trim();

            let city = city_input
                .strip_prefix("in ")
                .or_else(|| city_input.strip_prefix("In "))
                .unwrap_or(city_input);

            if city.trim().is_empty() {
                println!("\nAI: Please enter a city name.\n");
                continue;
            }

            match get_weather(&client, city.trim()) {
                Ok(report) => println!("\nAI:\n{}\n", report),
                Err(error) => println!("\nWeather error: {}\n", error),
            }

            continue;
        }

        // Normal AI chatbot
        history.push(Message {
            role: "user".to_string(),
            content: input.to_string(),
        });

        let request = ChatRequest {
            model: "openai/gpt-oss-20b".to_string(),
            messages: history
                .iter()
                .map(|message| Message {
                    role: message.role.clone(),
                    content: message.content.clone(),
                })
                .collect(),
        };

        let result = client
            .post("https://api.groq.com/openai/v1/chat/completions")
            .bearer_auth(&api_key)
            .json(&request)
            .send()?
            .error_for_status()?
            .json::<ChatResponse>()?;

        let answer = result
            .choices
            .first()
            .ok_or("No response received")?
            .message
            .content
            .clone();

        println!("\nAI: {}\n", answer);

        history.push(Message {
            role: "assistant".to_string(),
            content: answer,
        });
    }

    Ok(())
}
