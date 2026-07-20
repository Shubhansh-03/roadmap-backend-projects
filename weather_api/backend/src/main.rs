use actix_web::{App, HttpRequest, HttpResponse, HttpServer, Responder, web};
use redis::AsyncCommands;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::env;

const RATE_LIMIT: u8 = 10;

#[derive(Deserialize)]
struct WeatherRequest {
    location: Option<String>,
}

#[derive(Serialize)]
struct ErrorResponse {
    error: String,
}

async fn health() -> impl Responder {
    HttpResponse::Ok().json(serde_json::json!({"status": "hehe"}))
}

async fn weather(
    req: HttpRequest,
    query: web::Query<WeatherRequest>,
    redis_client: web::Data<redis::Client>,
    http_client: web::Data<Client>,
) -> impl Responder {
    let location = match &query.location {
        Some(loc) if !loc.trim().is_empty() => loc.trim(),
        _ => {
            return HttpResponse::BadRequest().json(ErrorResponse {
                error: "location is required".to_string(),
            });
        }
    };

    let mut con = match redis_client.get_multiplexed_async_connection().await {
        Ok(c) => c,
        Err(_) => {
            return HttpResponse::InternalServerError().json(ErrorResponse {
                error: "Redis connection failed".to_string(),
            });
        }
    };

    let ip = req
        .peer_addr()
        .map(|addr| addr.ip().to_string())
        .unwrap_or_else(|| "unknown".to_string());
    let rate_limit_key = format!("rate_limit:{}", ip);
    let current_requests: redis::RedisResult<u8> = con.get(&rate_limit_key).await;

    if let Ok(count) = current_requests
        && count >= RATE_LIMIT
    {
        return HttpResponse::TooManyRequests().json(ErrorResponse {
            error: "Rate limit exceeded".to_string(),
        });
    }

    con.incr(&rate_limit_key, 1).await.unwrap_or(());
    // Only set expire if it's the first request
    if let Ok(1u8) = con.get(&rate_limit_key).await {
        con.expire(&rate_limit_key, 60).await.unwrap_or(());
    }

    let cache_key = format!("weather:{}", location.to_lowercase());

    let cached_data: redis::RedisResult<String> = con.get(&cache_key).await;
    if let Ok(data) = cached_data
        && !data.is_empty()
    {
        let json: serde_json::Value = serde_json::from_str(&data).unwrap_or_default();
        return HttpResponse::Ok().json(json);
    }

    let api_key = env::var("WEATHER_API_KEY").unwrap_or_default();
    if api_key.is_empty() {
        return HttpResponse::InternalServerError().json(ErrorResponse {
            error: "WEATHER_API_KEY not configured".to_string(),
        });
    }

    let url = format!(
        "https://weather.visualcrossing.com/VisualCrossingWebServices/rest/services/timeline/{}?key={}",
        urlencoding::encode(location),
        api_key
    );

    let res = match http_client.get(&url).send().await {
        Ok(res) => res,
        Err(_) => {
            return HttpResponse::BadGateway().json(ErrorResponse {
                error: "Failed to fetch from 3rd party API".to_string(),
            });
        }
    };

    if !res.status().is_success() {
        return HttpResponse::BadGateway().json(ErrorResponse {
            error: format!("3rd party API error: {}", res.status()),
        });
    }

    let weather_data = match res.text().await {
        Ok(text) => text,
        Err(_) => {
            return HttpResponse::InternalServerError().json(ErrorResponse {
                error: "Failed to read API response".to_string(),
            });
        }
    };

    let _: () = con
        .set_ex(&cache_key, &weather_data, 43200)
        .await
        .unwrap_or(());

    let json: serde_json::Value = serde_json::from_str(&weather_data).unwrap_or_default();
    HttpResponse::Ok().json(json)
}

fn configure_views(app: &mut web::ServiceConfig) {
    app.route("/get", web::get().to(weather))
        .route("/health", web::get().to(health));
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    dotenvy::dotenv().ok();

    let redis_url = env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".to_string());
    let redis_client = redis::Client::open(redis_url).expect("Invalid Redis URL");

    let shared_redis = web::Data::new(redis_client);

    let http_client = web::Data::new(Client::new());

    println!("Starting server on 127.0.0.1:8000");

    HttpServer::new(move || {
        App::new()
            .app_data(shared_redis.clone())
            .app_data(http_client.clone())
            .configure(configure_views)
    })
    .bind(("127.0.0.1", 8000))?
    .workers(4)
    .run()
    .await
}
